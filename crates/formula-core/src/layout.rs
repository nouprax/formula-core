//! TeX-style math layout (simplified TeXbook Appendix G) driven by OpenType
//! `MATH` constants. Produces a [`DisplayList`].

use crate::ast::Span;
use crate::ast::{
    AdjustedLimits, Array, AtomClass, ColumnAlign, Enclose, EquationKind, GenFrac, Interline,
    LapSide, Length, LengthUnit, Limits, LineStyle, Node, Notation, Operator, Position, Strike,
    Style, Text, TextPiece,
};
use std::collections::BTreeMap;

use crate::display::{Color, DisplayList, Glyph, IR_VERSION, Item, Link, Path, Rule};
use crate::font::{Corner, GlyphAssembly, GlyphMetrics, GlyphPart, MathConstants, MathFont};
use crate::shapes;
use crate::variants::Variant;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::Poll;

use crate::stack::Out;

mod bussproofs;
mod mhchem;

/// Where something `slack` narrower than its space starts, aligned `align`.
fn align_in(align: ColumnAlign, slack: f32) -> f32 {
    match align {
        ColumnAlign::Left => 0.0,
        ColumnAlign::Center => slack / 2.0,
        ColumnAlign::Right => slack,
    }
}

/// The x-height of cmsy10 (`\fontdimen5\textfont2`, from its TFM), in em,
/// which mathtools spaces its brackets by.
const CMSY_XHEIGHT: f32 = 0.430_555;

/// 1pt in em (of a 10pt font, as TeX's are designed). TeX's dimensions
/// (`\nulldelimiterspace`, `\delimitershortfall`, `\scriptspace`) are
/// lengths of their own: unlike the fonts' parameters, they do not change
/// with the style.
const PT: f32 = 0.1;

/// TeX's `\nulldelimiterspace` (1.2pt in plain TeX and LaTeX): the width
/// of a null delimiter, and of the space on each side of a fraction.
const NULL_DELIMITER_SPACE: f32 = 1.2 * PT;

/// TeX's `\ifcase` on `\@tempcnta` computed by integer division: the case
/// for `ratio`, the last (`\else`) from 4 on.
fn case(ratio: f32) -> usize {
    (ratio.max(0.0).floor() as usize).min(4)
}

/// A TeX style together with whether it is cramped (TeXbook p. 140).
/// Cramped styles raise superscripts less; they apply to subscripts,
/// denominators, radicands and everything inside them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ms {
    level: Style,
    cramped: bool,
    /// The font size relative to the base size (`\large`, ...), on top of
    /// the style's script scaling.
    pub(crate) size: f32,
    /// `\color`: what is laid out without a color of its own gets this one.
    pub(crate) color: Option<Color>,
}

impl Ms {
    pub(crate) fn new(level: Style) -> Ms {
        Ms {
            level,
            cramped: false,
            size: 1.0,
            color: None,
        }
    }

    /// `level`, uncramped, at this size: what `\displaystyle` and friends
    /// switch to.
    fn with_level(self, level: Style) -> Ms {
        Ms {
            level,
            cramped: false,
            size: self.size,
            color: self.color,
        }
    }

    fn smaller(self) -> Style {
        match self.level {
            Style::Display | Style::Text => Style::Script,
            Style::Script | Style::ScriptScript => Style::ScriptScript,
        }
    }

    /// Superscripts and upper limits keep the crampedness.
    fn sup(self) -> Ms {
        Ms {
            level: self.smaller(),
            cramped: self.cramped,
            size: self.size,
            color: self.color,
        }
    }

    /// Subscripts and lower limits are cramped.
    fn sub(self) -> Ms {
        Ms {
            level: self.smaller(),
            cramped: true,
            size: self.size,
            color: self.color,
        }
    }

    fn fraction_level(self) -> Style {
        match self.level {
            Style::Display => Style::Text,
            _ => self.smaller(),
        }
    }

    /// Numerators keep the crampedness.
    fn num(self) -> Ms {
        Ms {
            level: self.fraction_level(),
            cramped: self.cramped,
            size: self.size,
            color: self.color,
        }
    }

    /// Denominators are cramped.
    fn den(self) -> Ms {
        Ms {
            level: self.fraction_level(),
            cramped: true,
            size: self.size,
            color: self.color,
        }
    }

    fn cramp(self) -> Ms {
        Ms {
            cramped: true,
            ..self
        }
    }

    fn is_display(self) -> bool {
        self.level == Style::Display
    }

    fn is_script(self) -> bool {
        matches!(self.level, Style::Script | Style::ScriptScript)
    }
}

/// Lays out `node` in `style`.
pub fn layout(node: &Node, font: &dyn MathFont, style: Style) -> DisplayList {
    let ctx = Ctx::new(font);
    finish(ctx.run(ctx.node(node, Ms::new(style))))
}

/// Turns a finished box into a draw list.
pub(crate) fn finish(b: LBox) -> DisplayList {
    let (items, links) = flatten(b.parts);
    DisplayList {
        version: IR_VERSION,
        width: b.width,
        // Smashed material is drawn but not counted in the box; the list's
        // bounds still cover it so renderers do not clip it.
        ascent: b.ascent.max(-b.ink_v.0),
        descent: b.descent.max(b.ink_v.1),
        ink_left: b.ink.0.min(0.0),
        ink_right: b.ink.1.max(b.width),
        items,
        tags: Vec::new(),
        links,
    }
}

/// The glyph of a box that is one glyph at its left edge; it may sit off
/// the baseline (an operator centered on the axis).
fn single_glyph(b: &LBox) -> Option<Glyph> {
    if b.drawn != 1 {
        return None;
    }
    let (mut parts, mut dx, mut dy, mut color) = (b.parts.as_slice(), 0.0, 0.0, None);
    loop {
        // A `\ref`'s area is not drawn.
        let mut drawn = parts.iter().filter(|p| !matches!(p, Part::Link(_)));
        let (Some(part), None) = (drawn.next(), drawn.next()) else {
            return None;
        };
        match part {
            Part::Item(Item::Glyph(g)) => {
                let mut g = g.clone();
                g.x += dx;
                g.y += dy;
                if g.color.is_none() {
                    g.color = color;
                }
                return (g.x == 0.0).then_some(g);
            }
            Part::Group(group) => {
                dx += group.dx;
                dy += group.dy;
                color = group.color.or(color);
                parts = &group.parts;
            }
            _ => return None,
        }
    }
}

/// What a box draws: an item, a `\ref`'s area, or a box put in it.
#[derive(Debug, Clone)]
enum Part {
    Item(Item),
    Link(Link),
    Group(Rc<Group>),
}

/// A box put in another, moved by `(dx, dy)`, and what of it is drawn
/// without a color of its own given `color`. A box is put in the next one
/// out as a whole, so that each level of a formula does work for what it
/// adds, not for everything in it; [`finish`] moves each item into place
/// once (`Item::translate`, `Item::paint`).
#[derive(Debug, Clone)]
struct Group {
    dx: f32,
    dy: f32,
    color: Option<Color>,
    parts: Vec<Part>,
}

impl Drop for Group {
    /// Without recursion, as deep as a formula nests.
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.parts);
        while let Some(part) = pending.pop() {
            if let Part::Group(group) = part
                && let Ok(mut group) = Rc::try_unwrap(group)
            {
                pending.append(&mut group.parts);
            }
        }
    }
}

/// The items and links of `parts`, each moved into place and colored.
/// How many parts [`LBox::wrap`] moves one by one rather than grouping:
/// few enough that moving them takes no longer than a group would.
const MOVED_IN_PLACE: usize = 4;

fn flatten(parts: Vec<Part>) -> (Vec<Item>, Vec<Link>) {
    let (mut items, mut links) = (Vec::new(), Vec::new());
    // Each group's parts (in reverse, to pop them in order) and where they
    // go.
    let mut pending: Vec<(Vec<Part>, f32, f32, Option<Color>)> = vec![(parts, 0.0, 0.0, None)];
    pending[0].0.reverse();
    while let Some((parts, dx, dy, color)) = pending.last_mut() {
        let (dx, dy, color) = (*dx, *dy, *color);
        let Some(part) = parts.pop() else {
            pending.pop();
            continue;
        };
        match part {
            Part::Item(mut item) => {
                item.translate(dx, dy);
                if let Some(color) = color {
                    item.paint(color);
                }
                items.push(item);
            }
            Part::Link(mut link) => {
                link.x += dx;
                link.y += dy;
                links.push(link);
            }
            Part::Group(group) => {
                let group = Rc::try_unwrap(group).unwrap_or_else(|shared| (*shared).clone());
                let mut group = group;
                let (gdx, gdy, gcolor) = (group.dx, group.dy, group.color);
                let mut inner = std::mem::take(&mut group.parts);
                inner.reverse();
                // The innermost color wins, as it was given first.
                pending.push((inner, dx + gdx, dy + gdy, gcolor.or(color)));
            }
        }
    }
    (items, links)
}

/// An intermediate box. Items are relative to the box's left baseline origin.
#[derive(Debug, Default, Clone)]
pub(crate) struct LBox {
    pub(crate) width: f32,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    /// Italic correction of the box's last glyph, used to place superscripts.
    italic: f32,
    /// Horizontal ink extent `(left, right)` relative to the origin. Can lie
    /// outside `[0, width]`, e.g. for italic glyphs that overhang.
    ink: (f32, f32),
    /// Vertical ink extent `(top, bottom)`, downwards from the baseline. It
    /// only differs from `(-ascent, descent)` where `\smash` or a phantom
    /// made the reported size differ from what is drawn.
    ink_v: (f32, f32),
    /// What is drawn (and `\ref` areas), relative to the origin.
    parts: Vec<Part>,
    /// How many items are drawn.
    drawn: usize,
}

impl LBox {
    /// Draws `item` (in the box's coordinates); the box's size and ink
    /// are the caller's.
    fn push(&mut self, item: Item) {
        self.parts.push(Part::Item(item));
        self.drawn += 1;
    }

    /// The box's parts as one, moved by `(dx, dy)` and given `color`.
    fn wrap(&mut self, dx: f32, dy: f32, color: Option<Color>) {
        // A few parts that each move in a step (a glyph, a rule, a link, a
        // group of the box's own) are moved themselves: that takes no
        // more than making a group would.
        let in_place = self.parts.len() <= MOVED_IN_PLACE
            && self.parts.iter_mut().all(|part| match part {
                Part::Item(item) => matches!(item, Item::Glyph(_) | Item::Rule(_)),
                Part::Link(_) => true,
                Part::Group(group) => Rc::get_mut(group).is_some(),
            });
        if !in_place {
            let parts = std::mem::take(&mut self.parts);
            self.parts.push(Part::Group(Rc::new(Group {
                dx,
                dy,
                color,
                parts,
            })));
            return;
        }
        for part in &mut self.parts {
            match part {
                Part::Item(item) => {
                    item.translate(dx, dy);
                    if let Some(color) = color {
                        item.paint(color);
                    }
                }
                Part::Link(link) => {
                    link.x += dx;
                    link.y += dy;
                }
                Part::Group(group) => {
                    let group = Rc::get_mut(group).expect("the box's own");
                    group.dx += dx;
                    group.dy += dy;
                    // Its own color was given first.
                    group.color = group.color.or(color);
                }
            }
        }
    }

    /// Takes in the ink of `other`, put at `(dx, dy)`.
    fn add_ink(&mut self, other: &LBox, dx: f32, dy: f32) {
        if other.drawn > 0 {
            self.ink_v = (
                self.ink_v.0.min(other.ink_v.0 + dy),
                self.ink_v.1.max(other.ink_v.1 + dy),
            );
        }
        self.ink = (
            self.ink.0.min(other.ink.0 + dx),
            self.ink.1.max(other.ink.1 + dx),
        );
    }

    /// [`LBox::append`] of a copy of `other`.
    fn append_copy(&mut self, other: &LBox, dx: f32, dy: f32) {
        self.append(other.clone(), dx, dy);
    }

    pub(crate) fn append(&mut self, mut other: LBox, dx: f32, dy: f32) {
        self.add_ink(&other, dx, dy);
        if other.parts.is_empty() {
            return;
        }
        self.drawn += other.drawn;
        other.wrap(dx, dy, None);
        self.parts.append(&mut other.parts);
    }

    /// Gives everything drawn without a color of its own `color`.
    pub(crate) fn paint(&mut self, color: Color) {
        self.wrap(0.0, 0.0, Some(color));
    }

    /// [`LBox::paint`] with the color of `style`, if any.
    pub(crate) fn painted(mut self, style: Ms) -> LBox {
        if let Some(c) = style.color {
            self.paint(c);
        }
        self
    }

    /// The box's `\ref` area alone, `link` (those in it taken out: only
    /// the outermost reference is a link).
    fn only_link(&mut self, link: Link) {
        let mut pending: Vec<&mut Vec<Part>> = vec![&mut self.parts];
        while let Some(parts) = pending.pop() {
            parts.retain(|p| !matches!(p, Part::Link(_)));
            for part in parts.iter_mut() {
                if let Part::Group(group) = part {
                    pending.push(&mut Rc::make_mut(group).parts);
                }
            }
        }
        self.parts.push(Part::Link(link));
    }

    /// The items drawn, in place (for tests).
    #[cfg(test)]
    pub(crate) fn items(&self) -> Vec<Item> {
        flatten(self.parts.clone()).0
    }

    /// Draws `commands` (in the box's coordinates) as a filled path.
    fn push_path(&mut self, commands: Vec<crate::font::PathCmd>) {
        let path = Path {
            commands,
            color: None,
        };
        let Some((l, t, r, b)) = path.bounds() else {
            return;
        };
        self.ink = (self.ink.0.min(l), self.ink.1.max(r));
        self.ink_v = if self.drawn == 0 {
            (t, b)
        } else {
            (self.ink_v.0.min(t), self.ink_v.1.max(b))
        };
        self.push(Item::Path(path));
    }

    /// Moves the box's content up by `r` (down if negative).
    fn raise(&mut self, r: f32) {
        self.wrap(0.0, -r, None);
        self.ascent += r;
        self.descent -= r;
        self.ink_v = (self.ink_v.0 - r, self.ink_v.1 - r);
    }
}

/// One atom of a list laid out as a row, with the inter-atom space before it
/// (TeX rule 20) and its effective class.
pub(crate) struct Piece {
    pub(crate) b: LBox,
    pub(crate) space_before: f32,
    pub(crate) class: Option<AtomClass>,
    /// An explicit space (`\kern`, `\quad`, ...): glue or a kern, which
    /// TeX discards at the start of a line (tex.web §879).
    pub(crate) discardable: bool,
}

/// An item of a laid-out list: an atom, an explicit penalty, or a
/// discretionary break with what it shows at the end of a broken line.
pub(crate) enum Elem {
    Piece(Piece),
    Penalty(i32),
    Discretionary(LBox),
}

/// The labels `\ref` looks up: a formula's own, if any, which win, and
/// the others.
type Labels<'a> = (
    Option<&'a BTreeMap<String, String>>,
    &'a BTreeMap<String, String>,
);

/// An `\adjustlimits`, a style, whether in a reference's tag, and its
/// layout there.
type Adjusted = (Rc<AdjustedLimits>, Ms, bool, LBox);

pub(crate) struct Ctx<'a> {
    font: &'a dyn MathFont,
    c: &'a MathConstants,
    /// Known equation labels and their tags, for `\ref` and `\eqref`:
    /// the formula's own (which win), then the others.
    labels: Option<Labels<'a>>,
    /// Whether a reference's tag is being laid out: a tag can contain
    /// `$\ref{...}$`, even of itself, so references inside it are not
    /// expanded again.
    in_reference: std::cell::Cell<bool>,
    /// Labels referred to but not known, whether or not the reference is
    /// drawn (it may be in a `\phantom`).
    missing: std::cell::RefCell<std::collections::BTreeSet<String>>,
    /// The labels of extensible arrows laid out so far, by the node's
    /// address: each with the node (an address can be reused by another
    /// node), the style, whether in a reference, and its box. See
    /// [`Ctx::with_arrow_label`].
    arrow_labels: std::cell::RefCell<ArrowLabels>,
    /// Each `\adjustlimits` laid out so far, in a style: its layout
    /// measures its operators and limits in other styles, so nested ones
    /// would be set again and again.
    /// (Keyed by whether a reference's tag is being laid out too.)
    adjusted: std::cell::RefCell<Vec<Adjusted>>,
    /// The height and depth of the display whose sides are being laid out
    /// (an [`Array`]'s `sides`), for the [`Node::DisplayDelimiter`]s in
    /// them.
    display_extent: std::cell::Cell<Option<(f32, f32)>>,
    /// The stack of calls the layout of each node goes on
    /// ([`crate::stack`]).
    calls: crate::stack::Calls,
}

/// [`Ctx`]'s arrow labels.
type ArrowLabels = std::collections::HashMap<*const Node, Vec<(Rc<Node>, Ms, bool, LBox)>>;

/// A row of a laid-out array: its baseline (down from the array's), and its
/// height and depth (at least a strut's).
#[derive(Debug, Clone, Copy)]
pub(crate) struct RowExtent {
    pub(crate) baseline: f32,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
}

impl<'a> Ctx<'a> {
    pub(crate) fn new(font: &'a dyn MathFont) -> Self {
        Ctx {
            font,
            c: font.constants(),
            labels: None,
            in_reference: std::cell::Cell::new(false),
            missing: Default::default(),
            arrow_labels: Default::default(),
            adjusted: Default::default(),
            display_extent: Default::default(),
            calls: crate::stack::Calls::new(),
        }
    }

    pub(crate) fn with_labels(
        font: &'a dyn MathFont,
        labels: &'a BTreeMap<String, String>,
    ) -> Self {
        Ctx {
            labels: Some((None, labels)),
            ..Ctx::new(font)
        }
    }

    /// [`Ctx::with_labels`] of `labels` and a formula's `own`, which win
    /// (looked up in both, so that neither is copied into the other).
    pub(crate) fn with_own_labels(
        font: &'a dyn MathFont,
        labels: &'a BTreeMap<String, String>,
        own: &'a BTreeMap<String, String>,
    ) -> Self {
        Ctx {
            labels: Some((Some(own), labels)),
            ..Ctx::new(font)
        }
    }

    /// Text, as in `\text` or a `\tag`: upright glyphs (letters and digits
    /// in `variant` if given), spaces as the font's space, and its in-line
    /// math.
    pub(crate) async fn text(&self, text: &Text, variant: Option<Variant>, style: Ms) -> LBox {
        let s = self.scale(style);
        let math_style = self.text_math_style(style);
        let mut out = LBox::default();
        for part in &text.parts {
            let b = match part {
                TextPiece::Plain(t) => self.plain_text(t, variant, s),
                TextPiece::Math(node) => self.node(node, math_style).await,
            };
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    /// The style of `$...$` math in text set in `style`: in-line, so text
    /// style in a display.
    pub(crate) fn text_math_style(&self, style: Ms) -> Ms {
        Ms {
            level: if style.level == Style::Display {
                Style::Text
            } else {
                style.level
            },
            cramped: style.cramped,
            size: style.size,
            color: style.color,
        }
    }

    pub(crate) fn plain_text(&self, text: &str, variant: Option<Variant>, s: f32) -> LBox {
        let mut out = LBox::default();
        for ch in text.chars() {
            if ch.is_whitespace() {
                out.width += self.font.glyph(' ').map_or(0.25, |m| m.advance) * s;
                continue;
            }
            let ch = variant.map_or(ch, |v| crate::variants::styled(ch, v));
            let b = self.glyph_scaled(ch, s);
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    /// The labels referred to so far that were not known.
    pub(crate) fn take_missing(&self) -> std::collections::BTreeSet<String> {
        self.missing.take()
    }

    /// `tag` in tag form `form`: its left and right as text, the tag in
    /// the form's font.
    pub(crate) async fn tag_text(&self, form: &crate::ast::TagForm, tag: &Text, style: Ms) -> LBox {
        let mut out = LBox::default();
        for (text, variant) in [
            (&form.left, None),
            (tag, form.variant()),
            (&form.right, None),
        ] {
            let b = self.text(text, variant, style).await;
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let x = out.width;
            out.width += b.width;
            out.append(b, x, 0.0);
        }
        out
    }

    /// `\ref` / `\eqref`: the label's tag, `???` if unknown, marked as a
    /// link.
    async fn reference(
        &self,
        label: &str,
        eq: Option<&crate::ast::TagForm>,
        definitions: &crate::ast::RefContext,
        style: Ms,
    ) -> LBox {
        let known = self
            .labels
            .filter(|_| !self.in_reference.get())
            .and_then(|(own, labels)| own.and_then(|o| o.get(label)).or_else(|| labels.get(label)));
        if known.is_none() && !self.in_reference.get() {
            self.missing.borrow_mut().insert(label.to_string());
        }
        let outer = self.in_reference.replace(true);
        // The tag's text, its math parsed with the definitions in effect
        // where the reference is, as MathJax parses it there.
        let tag = known.map(|tag| definitions.text(tag, style.size));
        let mut b = match (tag, eq) {
            (Some(tag), Some(form)) => self.tag_text(form, &tag, style).await,
            (Some(tag), None) => self.text(&tag, None, style).await,
            (None, _) => self.text(&Text::plain("???"), None, style).await,
        };
        self.in_reference.set(outer);
        // Only the outermost reference is a link.
        b.only_link(Link {
            label: label.to_string(),
            defined: known.is_some(),
            x: 0.0,
            y: -b.ascent,
            width: b.width,
            height: b.ascent + b.descent,
        });
        b
    }

    /// A length from the input in `style`: em and ex follow the font size
    /// but not the math style, as TeX takes them from the text font; mu
    /// follow both; absolute units neither.
    pub(crate) fn length(&self, length: Length, style: Ms) -> f32 {
        match length.unit {
            LengthUnit::Font => length.em * style.size,
            LengthUnit::Math => length.em * self.scale(style),
            LengthUnit::Absolute => length.em,
        }
    }

    pub(crate) fn scale(&self, style: Ms) -> f32 {
        style.size
            * match style.level {
                Style::Display | Style::Text => 1.0,
                Style::Script => self.c.script_percent_scale_down,
                Style::ScriptScript => self.c.script_script_percent_scale_down,
            }
    }

    /// Lays out `node` in `style`.
    ///
    /// Each level of nesting passes through here, so this frame is paid
    /// once per level: it only looks up the node's layout and calls it.
    /// The layouts are functions of their own, each with its own frame,
    /// and only the one in use is on the stack. (In a debug build, one
    /// function's frame holds every arm's locals and temporaries side by
    /// side.)
    ///
    /// A node that only passes another on (an atom, a `\mathchoice`) is
    /// passed through here, and a leaf (a symbol, a space) is laid out
    /// here, with no frame of its own.
    pub(crate) fn node<'b>(&'b self, mut node: &'b Node, mut style: Ms) -> Laid<'b, 'a> {
        loop {
            node = match node {
                Node::Atom { body, .. } => body,
                // Handled by `row`; on its own it is empty.
                // Only a broken display uses its alignment (`linebreak.rs`).
                Node::IndentAlign { body, .. } => body,
                Node::Choice(choices, _) => chosen(choices, style),
                // The display branch is `\textstyle X`: `X` in text style.
                Node::TextChoice(body, _) => {
                    if style.level == Style::Display {
                        style = style.with_level(Style::Text);
                    }
                    body
                }
                _ => break,
            };
        }
        match self.leaf(node, style) {
            Some(b) => Laid::Leaf(Some(b)),
            None => Laid::Call(self.calls.call_made(Lay {
                ctx: self,
                node,
                style,
            })),
        }
    }

    /// The layout of `node` if it is a leaf, which lays out no other node.
    fn leaf(&self, node: &Node, style: Ms) -> Option<LBox> {
        Some(match node {
            Node::Symbol { ch, .. } => self.symbol(*ch, style),
            Node::StyleSwitch(_, _)
            | Node::SizeSwitch(_, _)
            | Node::NonScript { .. }
            | Node::ColorSwitch(_, _)
            | Node::Discretionary { .. } => LBox::default(),
            // Penalties only matter to line breaking; see `elems`.
            Node::Penalty(_, _) => LBox::default(),
            Node::Space(em, _) => self.space(*em, style),
            Node::Kern(length, _) => self.kern(*length, style),
            Node::Strut { height, depth, .. } => self.strut(*height, *depth, style),
            Node::XMathStrut { up, down, .. } => self.xmathstrut(*up, *down, style),
            Node::Rule { .. } => self.rule_node(node, style),
            // Outside \left ... \right (which lays it out itself) it has
            // nothing to grow with.
            Node::Middle(delim, _) => self.delimiter(*delim, 0.0, style),
            Node::SizedDelimiter { delim, height, .. } => {
                self.sized_delimiter(*delim, *height, style)
            }
            // Its array lays its dots out (`Ctx::dots_for`); its own box is
            // empty, as its natural width is its leaders'.
            Node::DotsFor { .. } => LBox::default(),
            Node::DisplayDelimiter {
                delim,
                open,
                numcases,
                ..
            } => self.display_delimiter(*delim, *open, *numcases, style),
            _ => return None,
        })
    }

    /// Runs `layout` (of this context) to its end: where a layout starts.
    pub(crate) fn run<T>(&self, layout: impl Future<Output = T>) -> T {
        self.calls.run(layout)
    }

    /// A character without scripts: rule 17, it includes its italic
    /// correction in its width (scripts use it instead, rule 18).
    fn symbol(&self, ch: char, style: Ms) -> LBox {
        let mut b = self.glyph(ch, style);
        b.width += b.italic;
        b.italic = 0.0;
        b
    }

    /// Display equations in-line: laid out with their tags by `equations`;
    /// elsewhere only the body.
    async fn inline_equations(&self, eq: &crate::ast::Equations, style: Ms) -> LBox {
        match eq.kind {
            EquationKind::Display | EquationKind::Equation => self.row(&eq.body, style).await,
            _ => match eq.body.as_slice() {
                [Node::Array(array, _)] => self.array(array.as_ref(), style).await,
                other => self.row(other, style).await,
            },
        }
    }

    /// A `\vbox` (`\vtop`, `\vcenter`) `width` wide: its body broken into
    /// lines of that width.
    async fn paragraph_box(&self, body: &Node, position: Position, width: f32, style: Ms) -> LBox {
        let items = match body {
            Node::Row(items, _) => items.as_slice(),
            other => std::slice::from_ref(other),
        };
        // \hsize already carries the font size it was set at; only a
        // script style scales it.
        let w = width * self.scale(style) / style.size;
        let (lines, end) = crate::linebreak::paragraph(self, items, style, w).await;
        self.stack_lines(lines, w, position, style, end.size)
    }

    /// A `\vbox` (`\vtop`, `\vcenter`) of its natural width.
    async fn vbox(&self, body: &Node, position: Position, style: Ms) -> LBox {
        let mut b = self.node(body, style).await;
        if position == Position::Center {
            // TeX's \vcenter: height plus depth, centered on the axis.
            let total = b.ascent + b.descent;
            let ascent = self.c.axis_height * self.scale(style) + total / 2.0;
            b.raise(ascent - b.ascent);
        }
        b
    }

    /// `\parbox[position]{width}{text}`, at least `strut` tall and deep.
    async fn par_box(
        &self,
        text: &[Text],
        width: Length,
        position: Position,
        strut: (f32, f32),
        style: Ms,
    ) -> LBox {
        let w = self.length(width, style);
        let mut lines = crate::paragraph::text_lines(self, text, None, style, w).await;
        if let Some(first) = lines.first_mut() {
            first.ascent = first.ascent.max(strut.0 * style.size);
        }
        if let Some(last) = lines.last_mut() {
            last.descent = last.descent.max(strut.1 * style.size);
        }
        self.stack_lines(lines, w, position, style, style.size)
    }

    /// A space `em` wide, in the style's em.
    fn space(&self, em: f32, style: Ms) -> LBox {
        LBox {
            width: em * self.scale(style),
            ..LBox::default()
        }
    }

    /// A kern `length` wide.
    fn kern(&self, length: Length, style: Ms) -> LBox {
        LBox {
            width: self.length(length, style),
            ..LBox::default()
        }
    }

    /// `\frac{num}{den}`.
    async fn plain_frac(&self, num: &Node, den: &Node, style: Ms) -> LBox {
        self.frac(
            num,
            den,
            style,
            style,
            None,
            true,
            (ColumnAlign::Center, ColumnAlign::Center),
        )
        .await
    }

    /// A phantom of `body`: its width if `h`, its height and depth if `v`.
    async fn phantom(&self, body: &Node, h: bool, v: bool, style: Ms) -> LBox {
        let b = self.node(body, style).await;
        LBox {
            width: if h { b.width } else { 0.0 },
            ascent: if v { b.ascent } else { 0.0 },
            descent: if v { b.descent } else { 0.0 },
            ..LBox::default()
        }
    }

    /// An empty box half as wide as `body`.
    async fn half_phantom(&self, body: &Node, style: Ms) -> LBox {
        LBox {
            width: self.node(body, style).await.width / 2.0,
            ..LBox::default()
        }
    }

    /// `\smash`: `body` without its height if `top`, its depth if `bottom`.
    async fn smash(&self, body: &Node, top: bool, bottom: bool, style: Ms) -> LBox {
        let mut b = self.node(body, style).await;
        if top {
            b.ascent = 0.0;
        }
        if bottom {
            b.descent = 0.0;
        }
        b
    }

    /// An empty box `height` tall and `depth` deep, in em.
    fn strut(&self, height: f32, depth: f32, style: Ms) -> LBox {
        let s = self.scale(style);
        LBox {
            ascent: height * s,
            descent: depth * s,
            ..LBox::default()
        }
    }

    /// An extensible arrow, `\xrightarrow` and friends.
    async fn xarrow_node(&self, node: &Node, style: Ms) -> LBox {
        let Node::XArrow {
            ch,
            over,
            under,
            kerns,
            under_kerns,
            natural,
            ..
        } = node
        else {
            unreachable!("an extensible arrow")
        };
        let (natural, least) = match natural {
            Some(crate::ast::ArrowWidth::Glyph(c)) => (*c, 0.0),
            Some(crate::ast::ArrowWidth::Length(w)) => (*ch, self.length(*w, style)),
            None => (*ch, 0.0),
        };
        self.xarrow(
            (*ch, natural, least),
            over.as_ref(),
            under.as_ref(),
            (*kerns, *under_kerns),
            style,
        )
        .await
    }

    /// `body` moved right by `dx` and up by `dy`, its size unchanged but
    /// for its height and depth.
    async fn shift(&self, dx: Length, dy: Length, body: &Node, style: Ms) -> LBox {
        let (dx, dy) = (self.length(dx, style), self.length(dy, style));
        let b = self.node(body, style).await;
        let mut out = LBox {
            width: b.width,
            ascent: (b.ascent + dy).max(0.0),
            descent: (b.descent - dy).max(0.0),
            ..LBox::default()
        };
        out.append(b, dx, -dy);
        out
    }

    /// units' `\nicefrac` ([`Node::NiceFrac`]), as nicefrac.sty's
    /// `\@UnitsNiceFrac` sets it in this style: the numerator, in
    /// `\scriptstyle` (`\scriptscriptstyle` in script styles), raised by
    /// the difference of Computer Modern's `M` heights (cmr10's, cmr7's and
    /// cmr5's 6.83pt, 4.78pt and 3.42pt: 2.05pt in display and text, 1.37pt
    /// in script and scriptscript); `\mkern-2mu/\mkern-1mu`; the
    /// denominator in the numerator's style.
    async fn nice_frac(&self, num: &Node, den: &Node, style: Ms) -> LBox {
        let (inner, raise) = match style.level {
            Style::Display | Style::Text => (Style::Script, 0.205),
            Style::Script | Style::ScriptScript => (Style::ScriptScript, 0.137),
        };
        let part = |body: &Node| {
            Node::Row(
                vec![Node::StyleSwitch(inner, Span::NONE), body.clone()],
                Span::NONE,
            )
        };
        let row = Node::Row(
            vec![
                Node::Shift {
                    dx: Length::font(0.0),
                    dy: Length::font(raise),
                    body: Box::new(part(num)),
                    span: Span::NONE,
                },
                Node::Space(-2.0 / 18.0, Span::NONE),
                Node::Symbol {
                    ch: '/',
                    class: AtomClass::Ord,
                    span: Span::NONE,
                },
                Node::Space(-1.0 / 18.0, Span::NONE),
                part(den),
            ],
            Span::NONE,
        );
        self.node(&row, style).await
    }

    /// `\llap`, `\rlap`, `\clap`: `body` with no width, sticking out to
    /// the `side`.
    async fn lap(&self, side: LapSide, body: &Node, style: Ms) -> LBox {
        let b = self.node(body, style).await;
        let mut out = LBox {
            ascent: b.ascent,
            descent: b.descent,
            ..LBox::default()
        };
        let x = match side {
            LapSide::Left => -b.width,
            LapSide::Right => 0.0,
            LapSide::Center => -b.width / 2.0,
        };
        out.append(b, x, 0.0);
        out
    }

    /// mathtools' `\xmathstrut`: a phantom `(` of the style, `up` taller and
    /// `down` deeper (times its height and depth).
    fn xmathstrut(&self, up: f32, down: f32, style: Ms) -> LBox {
        let paren = self.glyph('(', style);
        let total = paren.ascent + paren.descent;
        LBox {
            ascent: paren.ascent + up * total,
            descent: paren.descent + down * total,
            ..LBox::default()
        }
    }

    /// `body` in the cramped style, at `level` if given.
    async fn cramped(&self, level: Option<Style>, body: &Node, style: Ms) -> LBox {
        let inner = level.map_or(style, |l| style.with_level(l)).cramp();
        self.node(body, inner).await
    }

    /// A framed box (`\fbox`, `\bbox`, ...).
    async fn frame_node(&self, node: &Node, style: Ms) -> LBox {
        let Node::Frame {
            body,
            padding,
            rule,
            width,
            align,
            background,
            rule_color,
            rule_style,
            ..
        } = node
        else {
            unreachable!("a frame")
        };
        self.frame(
            body,
            (*padding, *rule),
            *width,
            *align,
            (*background, *rule_color, *rule_style),
            style,
        )
        .await
    }

    /// `\cancel` and friends, or `\cancelto` `to`, of `body`.
    async fn cancel_node(
        &self,
        strike: Strike,
        body: &Node,
        to: Option<&Node>,
        thickness: Option<Length>,
        style: Ms,
    ) -> LBox {
        let width = thickness.map_or(0.4 * PT, |t| self.length(t, style));
        match to {
            None => self.cancel(strike, body, width, style).await,
            Some(to) => self.cancel_to(to, body, width, style).await,
        }
    }

    /// `body` in `color`.
    /// html's `\style` ([`Node::Styled`]): the body's box, decorated.
    async fn styled(&self, node: &Node, style: Ms) -> LBox {
        let Node::Styled { body, .. } = node else {
            unreachable!("a styled node")
        };
        let b = self.node(body, styled_style(node, style)).await;
        self.decorated(b, node, style)
    }

    /// `b`, the box of a [`Node::Styled`]'s body (or of the node it is
    /// on, laid out for its scripts), in the style's border, background and
    /// color; the border, as CSS's, in the color unless it has its own.
    fn decorated(&self, b: LBox, node: &Node, style: Ms) -> LBox {
        let Node::Styled {
            color,
            background,
            rule,
            rule_color,
            rule_style,
            ..
        } = node
        else {
            return b;
        };
        let mut b = if background.is_some() || rule.em != 0.0 {
            self.frame_box(
                b,
                (Length::default(), *rule),
                None,
                ColumnAlign::Center,
                (*background, *rule_color, *rule_style),
                style,
            )
        } else {
            b
        };
        if let Some(color) = color {
            b.paint(*color);
        }
        b
    }

    async fn colored(&self, color: Color, body: &Node, style: Ms) -> LBox {
        let inner = Ms {
            color: Some(color),
            ..style
        };
        self.node(body, inner).await.painted(inner)
    }

    /// A rule (`\rule`, `\Rule`), or the space of one (`\Space`).
    fn rule_node(&self, node: &Node, style: Ms) -> LBox {
        let Node::Rule {
            width,
            height,
            depth,
            raise,
            visible,
            ..
        } = node
        else {
            unreachable!("a rule")
        };
        let raise = self.length(*raise, style);
        let w = self.length(*width, style);
        let h = self.length(*height, style) + raise;
        let d = self.length(*depth, style) - raise;
        let mut out = LBox {
            width: w,
            ascent: h.max(0.0),
            descent: d.max(0.0),
            ..LBox::default()
        };
        if *visible && w > 0.0 && h + d > 0.0 {
            out.ink = (0.0, w);
            out.ink_v = (-h, d);
            out.push(Item::Rule(Rule {
                x: 0.0,
                y: -h,
                width: w,
                height: h + d,
                color: None,
            }));
        }
        out
    }

    /// `base` with `over` above it and `under` below, as limits.
    async fn stack(
        &self,
        base: &Node,
        over: Option<&Node>,
        under: Option<&Node>,
        style: Ms,
    ) -> LBox {
        let base = self.node(base, style).await;
        self.limits_box(base, over, under, style).await
    }

    /// `\big` and friends: `delim` `height` em tall.
    /// amsmath's `\big` and friends (`\bBigg@`): `\left` of a `\vcenter to
    /// n\big@size`, where `\big@size` is 1.2 times the height and depth of
    /// `(` (`\Mathstrutbox@`) at the formula's size, whatever the style;
    /// `height` is n × 1.2. As for any `\left`, the delimiter may fall
    /// short of that by `\delimiterfactor` (901) and `\delimitershortfall`
    /// (5pt).
    fn sized_delimiter(&self, delim: Option<char>, height: f32, style: Ms) -> LBox {
        let paren = self.font.glyph('(').map_or(1.0, |m| m.ascent + m.descent);
        let h = height * paren * style.size;
        let target = (h * 0.901).max(h - 5.0 * PT);
        let mut b = self.delimiter(delim, target, style);
        // The box holds the \vcenter too, centered on the axis.
        let axis = self.c.axis_height * self.scale(style);
        b.ascent = b.ascent.max(axis + h / 2.0);
        b.descent = b.descent.max(h / 2.0 - axis);
        b
    }

    fn glyph_scaled(&self, ch: char, scale: f32) -> LBox {
        match self.font.glyph(ch).or_else(|| self.font.glyph('\u{FFFD}')) {
            Some(m) => self.glyph_box(m, ch, scale),
            None => LBox {
                width: 0.5 * scale,
                ..LBox::default()
            },
        }
    }

    fn glyph_box(&self, m: GlyphMetrics, ch: char, scale: f32) -> LBox {
        LBox {
            width: m.advance * scale,
            ascent: m.ascent * scale,
            descent: m.descent * scale,
            italic: m.italic_correction * scale,
            ink: (m.ink_left * scale, m.ink_right * scale),
            ink_v: (-m.ink_top * scale, -m.ink_bottom * scale),
            parts: vec![Part::Item(Item::Glyph(Glyph {
                font: 0,
                glyph_id: m.glyph_id,
                codepoint: ch,
                x: 0.0,
                y: 0.0,
                scale,
                color: None,
            }))],
            drawn: 1,
        }
    }

    /// The glyph for `ch` in `style`: script styles use the font's script
    /// alternates (OpenType `ssty`), as TeX uses the 7 pt and 5 pt designs.
    fn metrics(&self, ch: char, style: Ms) -> Option<GlyphMetrics> {
        match style.level {
            Style::Display | Style::Text => self.font.glyph(ch),
            Style::Script => self.font.script_glyph(ch, 1),
            Style::ScriptScript => self.font.script_glyph(ch, 2),
        }
    }

    fn glyph(&self, ch: char, style: Ms) -> LBox {
        if let Some(b) = self.mhchem_glyph(ch, style) {
            return b;
        }
        let s = self.scale(style);
        match self.metrics(ch, style) {
            Some(m) => self.glyph_box(m, ch, s),
            None => self.glyph_scaled(ch, s),
        }
    }

    /// Cut-in kern (em) for a script at `corner` of `base`, a single glyph
    /// or not kerned (OpenType `MathKernInfo`, as XeTeX applies it). The
    /// script's own opposite corner counts too when the script is a single
    /// glyph (XeTeX's `script_g`, 0 for a script that is not a character).
    /// Each is measured at two heights, `at` in the base's coordinates (y
    /// up); the smaller sum wins.
    fn script_kern(
        &self,
        base: &LBox,
        script: &LBox,
        corner: Corner,
        at: [f32; 2],
        shift: f32,
    ) -> f32 {
        let opposite = match corner {
            Corner::TopRight => Corner::BottomLeft,
            Corner::BottomRight => Corner::TopLeft,
            Corner::TopLeft => Corner::BottomRight,
            Corner::BottomLeft => Corner::TopRight,
        };
        let Some(b) = single_glyph(base) else {
            return 0.0;
        };
        let s = single_glyph(script);
        // `h` is up from the box's baseline; the glyph's baseline is `g.y`
        // below it, and its kern heights are in its own unscaled em.
        let kern = |g: &Glyph, corner: Corner, h: f32| {
            g.scale * self.font.math_kern(g.glyph_id, corner, (h + g.y) / g.scale)
        };
        at.iter()
            .map(|&h| {
                kern(&b, corner, h) + s.as_ref().map_or(0.0, |s| kern(s, opposite, h - shift))
            })
            .fold(f32::INFINITY, f32::min)
    }

    async fn row(&self, nodes: &[Node], style: Ms) -> LBox {
        // Not through `row_with_style`: a frame less per level of nesting.
        join_elems(self.elems(nodes, style).await.0)
    }

    /// Lays out a list, following its style switches; also returns the style
    /// in effect at the end of the list.
    async fn row_with_style(&self, nodes: &[Node], style: Ms) -> (LBox, Ms) {
        let (elems, style) = self.elems(nodes, style).await;
        (join_elems(elems), style)
    }

    /// The break of a `\discretionary`: `pre_break`, in text style.
    async fn discretionary(&self, pre_break: &Node, style: Ms) -> Elem {
        let text = style.with_level(Style::Text);
        Elem::Discretionary(self.node(pre_break, text).await.painted(style))
    }

    /// Adds to `out` the piece of a list that `node`, laid out as `b`,
    /// makes, with the space between the `classes` of the atoms before it
    /// and of it.
    fn push_piece(
        &self,
        out: &mut Vec<Elem>,
        b: LBox,
        node: &Node,
        (prev, class): (Option<AtomClass>, Option<AtomClass>),
        style: Ms,
    ) {
        let space_before = match (prev, class) {
            (Some(l), Some(r)) => spacing_mu(l, r, style) * self.scale(style) / 18.0,
            _ => 0.0,
        };
        out.push(Elem::Piece(Piece {
            b: b.painted(style),
            space_before,
            class,
            discardable: matches!(node, Node::Space(_, _) | Node::Kern(_, _)),
        }));
    }

    /// Lays out each atom of a list on its own, with the space before it,
    /// keeping explicit penalties: the row, before it is joined into a line.
    pub(crate) async fn elems(&self, nodes: &[Node], style: Ms) -> (Vec<Elem>, Ms) {
        let resolved;
        let nodes = if nodes
            .iter()
            .any(|n| matches!(n, Node::Choice(_, _) | Node::TextChoice(_, _)))
        {
            resolved = resolve_choices(nodes, style);
            &resolved[..]
        } else {
            nodes
        };
        let classes = effective_classes(nodes);
        let mut style = style;
        let mut out = Vec::with_capacity(nodes.len());
        let mut prev: Option<AtomClass> = None;
        // After `\nonscript` in a script style: drop the next space.
        let mut nonscript = false;
        // The box of the atom after `\prescript`'s scripts, laid out for
        // them: its index and the box (boxed, out of this frame).
        let mut ahead: Option<Box<(usize, LBox)>> = None;
        for (i, node) in nodes.iter().enumerate() {
            let class = classes[i];
            if self
                .list_item(node, &mut style, &mut nonscript, &mut out)
                .await
            {
                continue;
            }
            // The one recursive call (or the prescripts'), so that this
            // frame, paid at every level of nesting, holds one call's
            // temporaries.
            let b = if ahead.is_some() || matches!(node, Node::PreScripts(_, _)) {
                // Boxed: a frame several times the size of the rest of
                // this one, which every row's frame would hold.
                Box::pin(self.prescript_piece(nodes, i, &mut ahead, style)).await
            } else {
                self.node(node, style).await
            };
            self.push_piece(&mut out, b, node, (prev, class), style);
            if class.is_some() {
                prev = class;
            }
        }
        (out, style)
    }

    /// Takes `node` into a list in `style` if it is not an atom: a switch
    /// (which changes `style`), `\nonscript` (which sets `nonscript` for
    /// the next item), a penalty or a discretionary (added to `out`), or a
    /// space dropped after `\nonscript`. Whether it was one.
    async fn list_item(
        &self,
        node: &Node,
        style: &mut Ms,
        nonscript: &mut bool,
        out: &mut Vec<Elem>,
    ) -> bool {
        let drop_space = std::mem::take(nonscript);
        match node {
            // Not cramped, as in TeX; the spacing context carries on.
            Node::StyleSwitch(level, _) => *style = style.with_level(*level),
            Node::SizeSwitch(size, _) => style.size = *size,
            Node::ColorSwitch(color, _) => style.color = *color,
            Node::NonScript { .. } => *nonscript = style.is_script(),
            Node::Space(_, _) | Node::Kern(_, _) if drop_space => {}
            Node::Penalty(p, _) => out.push(Elem::Penalty(*p)),
            Node::Discretionary { pre_break, .. } => {
                out.push(self.discretionary(pre_break, *style).await)
            }
            _ => return false,
        }
        true
    }

    /// The box of `nodes[i]` in a list around `\prescript`: laid out
    /// already in `ahead` as the atom after one, or the prescripts (with
    /// the atom after them kept in `ahead`).
    async fn prescript_piece(
        &self,
        nodes: &[Node],
        i: usize,
        ahead: &mut Option<Box<(usize, LBox)>>,
        style: Ms,
    ) -> LBox {
        if let Some(known) = ahead.take() {
            let (at, b) = *known;
            if at == i {
                return b;
            }
        }
        match &nodes[i] {
            Node::PreScripts(parts, _) => {
                let (b, next) = self.prescripts_ahead(parts, nodes.get(i + 1), style).await;
                *ahead = next.map(|n| Box::new((i + 1, n)));
                b
            }
            node => self.node(node, style).await,
        }
    }

    /// `\prescript`'s scripts `parts`, measured on `next`, the item after
    /// them, if it is an atom: their box, and the atom's, laid out once for
    /// both.
    async fn prescripts_ahead(
        &self,
        parts: &[Node; 2],
        next: Option<&Node>,
        style: Ms,
    ) -> (LBox, Option<LBox>) {
        // Matches, not `Option::map`, whose frames would be on the stack
        // while the atom is laid out.
        let next = match next {
            Some(n) if atom_after_prescript(n) => Some(self.atom_after_prescript(n, style).await),
            _ => None,
        };
        let size = next.as_ref().map(|(size, _)| *size);
        let b = self.prescripts(parts, size, style).await;
        (b, next.map(|(_, b)| b))
    }

    /// The atom `n` after `\prescript`'s scripts: its height and depth
    /// without scripts attached to it (`\vphantom{arg}`), and its box.
    async fn atom_after_prescript(&self, n: &Node, style: Ms) -> ((f32, f32), LBox) {
        match n {
            Node::Scripts { base, sup, sub, .. } => {
                let b = self.script_base(base, style).await;
                let size = (b.ascent, b.descent);
                (
                    size,
                    self.scripted(base, sup.as_deref(), sub.as_deref(), Some(b), style)
                        .await,
                )
            }
            n => {
                let b = self.node(n, style).await;
                ((b.ascent, b.descent), b)
            }
        }
    }

    /// Whether scripts on `base` are limits, above and below it.
    fn takes_limits(base: &Node, style: Ms) -> bool {
        match base.unstyled() {
            // Labels on \overbrace / \underbrace go above / below.
            Node::Brace { limits, .. } => *limits,
            // As TeX's \displaylimits.
            Node::SideSet(_, _) => style.is_display(),
            Node::Operator { limits, .. } => match limits {
                Limits::Always => true,
                Limits::Never => false,
                Limits::Display => style.is_display(),
            },
            _ => false,
        }
    }

    /// The box of `base` that its scripts are attached to.
    async fn script_base(&self, base: &Node, style: Ms) -> LBox {
        // The box of the node the styles are on, decorated by each from
        // the inside out: the styles on it, outermost first.
        let mut styled = Vec::new();
        let (mut node, mut at) = (base, style);
        while let Node::Styled { body, .. } = node {
            styled.push((node, at));
            at = styled_style(node, at);
            node = body;
        }
        let mut b = match node {
            Node::Symbol { ch, .. } => self.glyph(*ch, at),
            other => self.node(other, at).await,
        };
        for (n, s) in styled.into_iter().rev() {
            b = self.decorated(b, n, s);
        }
        b
    }

    /// [`Node::Scripts`]: limits or scripts on `base`, whose box
    /// ([`Ctx::script_base`]) is `base_box` if laid out already.
    async fn scripted(
        &self,
        base: &Node,
        sup: Option<&Node>,
        sub: Option<&Node>,
        base_box: Option<LBox>,
        style: Ms,
    ) -> LBox {
        if Self::takes_limits(base, style) {
            // Matches, not `unwrap_or_else`, whose frames would be on the
            // stack while the base is laid out.
            let op = match base_box {
                Some(b) => b,
                None => self.node(base, style).await,
            };
            self.limits_box(op, sup, sub, style).await
        } else {
            self.scripts(base, sup, sub, base_box, style).await
        }
    }

    async fn scripts(
        &self,
        base: &Node,
        sup: Option<&Node>,
        sub: Option<&Node>,
        base_box: Option<LBox>,
        style: Ms,
    ) -> LBox {
        // What the scripts are on: the node a style (html's `\style`) is on.
        let core = base.unstyled();
        if let Node::Accent {
            accent,
            body,
            stretchy,
            ..
        } = core
        {
            // A styled one keeps its colors (the character its own style's,
            // else the accent's; the accent that of the style it is in); a
            // border or background makes it a box, below.
            if let (Node::Symbol { ch, .. }, Some(outer), Some(inner)) =
                (body.unstyled(), style_color(base), style_color(body))
            {
                let colors = (inner.or(outer), outer);
                // Boxed, as rare as it is large, which every scripts'
                // frame would hold.
                return Box::pin(self.accented_char_scripts(
                    (*accent, *ch, *stretchy),
                    sup,
                    sub,
                    colors,
                    style,
                ))
                .await;
            }
        }
        // TeX rule 18a: scripts on a box (not a single character) are placed
        // relative to the box's own height and depth. Operator names such as
        // `log` are treated like characters: with the font's
        // SubscriptBaselineDropMin (0.2 em in Latin Modern and New Computer
        // Modern Math, versus TeX's
        // 0.05 em) `\log_2` would get a far too low subscript.
        let char_base = matches!(
            core,
            Node::Symbol { .. }
                | Node::Operator {
                    op: Operator::Name(_),
                    ..
                }
        );
        // OpenType large operators (integrals) already include their slant in
        // the advance; the italic correction instead moves the subscript left.
        let large_op = matches!(
            core,
            Node::Operator {
                op: Operator::Large(_),
                ..
            }
        );
        let base = match base_box {
            Some(b) => b,
            None => self.script_base(base, style).await,
        };
        self.attach_scripts(base, char_base, large_op, sup, sub, style)
            .await
    }

    /// Attaches scripts to an already built base box (TeX rule 18).
    async fn attach_scripts(
        &self,
        base: LBox,
        char_base: bool,
        large_op: bool,
        sup: Option<&Node>,
        sub: Option<&Node>,
        style: Ms,
    ) -> LBox {
        // Matches, not `Option::map`, whose frames would be on the stack
        // while the scripts are laid out.
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let sup = match sup {
            Some(n) => Some(self.node(n, style.sup()).await),
            None => None,
        };
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let sub = match sub {
            Some(n) => Some(self.node(n, style.sub()).await),
            None => None,
        };
        self.attach_script_boxes(base, char_base, large_op, sup, sub, style)
    }

    /// [`Ctx::attach_scripts`] with the scripts laid out.
    fn attach_script_boxes(
        &self,
        base: LBox,
        char_base: bool,
        large_op: bool,
        sup: Option<LBox>,
        sub: Option<LBox>,
        style: Ms,
    ) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        // Rule 18a: the drops are the script size's (tex.web §756:
        // `sup_drop(t)`, `sub_drop(t)`, `t` the scripts' size).
        let t = self.scale(style.sup());
        let (min_up, min_down) = if char_base {
            (0.0, 0.0)
        } else {
            (
                base.ascent - c.superscript_baseline_drop_max * t,
                base.descent + c.subscript_baseline_drop_min * t,
            )
        };

        // Rule 18c: cramped styles raise superscripts less (TeX's sup3).
        let shift_up = if style.cramped {
            c.superscript_shift_up_cramped
        } else {
            c.superscript_shift_up
        };
        let mut sup_shift = sup.as_ref().map(|b| {
            (shift_up * s)
                .max(min_up)
                .max(b.descent + c.superscript_bottom_min * s)
        });
        let mut sub_shift = sub.as_ref().map(|b| {
            (c.subscript_shift_down * s)
                .max(min_down)
                .max(b.ascent - c.subscript_top_max * s)
        });

        if let (Some(p), Some(b), Some(up), Some(down)) =
            (&sup, &sub, sup_shift.as_mut(), sub_shift.as_mut())
        {
            // Rule 18e (tex.web §759): only when the scripts are too close,
            // lower the subscript to the minimum gap, then raise both if the
            // superscript bottom is too low.
            let gap = (*up - p.descent) - (b.ascent - *down);
            let min = c.sub_superscript_gap_min * s;
            if gap < min {
                *down += min - gap;
                let psi = c.superscript_bottom_max_with_subscript * s - (*up - p.descent);
                if psi > 0.0 {
                    *up += psi;
                    *down -= psi;
                }
            }
        }

        let x = base.width;
        let (mut sup_x, mut sub_x) = if large_op {
            (x, x - base.italic)
        } else {
            (x + base.italic, x)
        };
        // Cut-in kerning: a superscript is measured at the base's top and at
        // its own bottom, a subscript at its own top and the base's bottom.
        if let (Some(b), Some(up)) = (&sup, sup_shift) {
            let at = [-base.ink_v.0, up - b.ink_v.1];
            sup_x += self.script_kern(&base, b, Corner::TopRight, at, up);
        }
        if let (Some(b), Some(down)) = (&sub, sub_shift) {
            let at = [-b.ink_v.0 - down, -base.ink_v.1];
            sub_x += self.script_kern(&base, b, Corner::BottomRight, at, -down);
        }
        let mut out = LBox {
            width: base.width,
            ascent: base.ascent,
            descent: base.descent,
            italic: 0.0,
            ink: (0.0, 0.0),
            ink_v: (0.0, 0.0),
            parts: Vec::new(),
            drawn: 0,
        };
        out.append(base, 0.0, 0.0);
        let mut right = x;
        if let (Some(b), Some(up)) = (sup, sup_shift) {
            out.ascent = out.ascent.max(up + b.ascent);
            right = right.max(sup_x + b.width);
            out.append(b, sup_x, -up);
        }
        if let (Some(b), Some(down)) = (sub, sub_shift) {
            out.descent = out.descent.max(down + b.descent);
            right = right.max(sub_x + b.width);
            out.append(b, sub_x, down);
        }
        // TeX's \scriptspace, a dimension that does not change with the
        // style (OpenType's SpaceAfterScript gives its value).
        out.width = right + c.space_after_script;
        out
    }

    /// A fraction (rule 15). `thickness` overrides the rule thickness (em);
    /// zero gives a stack without a rule (`\binom`). `pad` adds TeX's
    /// `\nulldelimiterspace` on each side, used when there are no delimiters.
    /// A fraction in `style`; its numerator starts at `outer`'s size.
    #[allow(clippy::too_many_arguments)]
    async fn frac(
        &self,
        num: &Node,
        den: &Node,
        style: Ms,
        outer: Ms,
        thickness: Option<f32>,
        pad: bool,
        aligns: (ColumnAlign, ColumnAlign),
    ) -> LBox {
        let n = self
            .node(
                num,
                Ms {
                    size: outer.size,
                    color: outer.color,
                    ..style.num()
                },
            )
            .await;
        let d = self.node(den, style.den()).await;
        self.frac_box(n, d, style, thickness, pad, aligns)
    }

    /// The fraction of the laid out numerator `n` and denominator `d` (kept
    /// out of [`Ctx::frac`], whose frame is on the stack while they are
    /// laid out).
    fn frac_box(
        &self,
        n: LBox,
        d: LBox,
        style: Ms,
        thickness: Option<f32>,
        pad: bool,
        (num_align, den_align): (ColumnAlign, ColumnAlign),
    ) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let display = style.is_display();
        let pad = if pad { NULL_DELIMITER_SPACE } else { 0.0 };
        let inner = n.width.max(d.width);

        if thickness == Some(0.0) {
            // Rule 15c: no rule; separate numerator and denominator by at
            // least StackGapMin, moving both apart equally.
            let (mut up, mut down, min) = if display {
                (
                    c.stack_top_display_style_shift_up,
                    c.stack_bottom_display_style_shift_down,
                    c.stack_display_style_gap_min,
                )
            } else {
                (
                    c.stack_top_shift_up,
                    c.stack_bottom_shift_down,
                    c.stack_gap_min,
                )
            };
            up *= s;
            down *= s;
            let gap = (up - n.descent) - (d.ascent - down);
            if gap < min * s {
                let half = (min * s - gap) / 2.0;
                up += half;
                down += half;
            }
            let mut out = LBox {
                width: inner + 2.0 * pad,
                ascent: up + n.ascent,
                descent: down + d.descent,
                ..LBox::default()
            };
            let num_slack = inner - n.width;
            let nx = pad
                + match num_align {
                    ColumnAlign::Left => 0.0,
                    ColumnAlign::Center => num_slack / 2.0,
                    ColumnAlign::Right => num_slack,
                };
            let dx = pad + align_in(den_align, inner - d.width);
            out.append(n, nx, -up);
            out.append(d, dx, down);
            return out;
        }

        // An explicit thickness (`\genfrac{}{}{2pt}...`) is absolute; only
        // the font's default scales with the style.
        let t = thickness.unwrap_or(c.fraction_rule_thickness * s);
        let axis = c.axis_height * s;
        let (mut num_shift, mut den_shift, gap_n, gap_d) = if display {
            (
                c.fraction_numerator_display_style_shift_up,
                c.fraction_denominator_display_style_shift_down,
                c.fraction_num_display_style_gap_min,
                c.fraction_denom_display_style_gap_min,
            )
        } else {
            (
                c.fraction_numerator_shift_up,
                c.fraction_denominator_shift_down,
                c.fraction_numerator_gap_min,
                c.fraction_denominator_gap_min,
            )
        };
        num_shift *= s;
        den_shift *= s;
        let (gap_n, gap_d) = match thickness {
            // Rule 15d with a custom rule: 3θ in display style, θ otherwise.
            Some(_) if display => (3.0 * t, 3.0 * t),
            Some(_) => (t, t),
            None => (gap_n * s, gap_d * s),
        };

        // Heights measured upwards from the baseline.
        let rule_top = axis + t / 2.0;
        let rule_bottom = axis - t / 2.0;
        if (num_shift - n.descent) - rule_top < gap_n {
            num_shift = rule_top + gap_n + n.descent;
        }
        if rule_bottom - (d.ascent - den_shift) < gap_d {
            den_shift = gap_d + d.ascent - rule_bottom;
        }

        let mut out = LBox {
            width: inner + 2.0 * pad,
            ascent: num_shift + n.ascent,
            descent: den_shift + d.descent,
            italic: 0.0,
            ink: (pad, pad + inner),
            ink_v: (-rule_top, -rule_top + t),
            parts: vec![Part::Item(Item::Rule(Rule {
                x: pad,
                y: -rule_top,
                width: inner,
                height: t,
                // The color after the numerator, past an `\over`.
                color: style.color,
            }))],
            drawn: 1,
        };
        let num_slack = inner - n.width;
        let nx = pad
            + match num_align {
                ColumnAlign::Left => 0.0,
                ColumnAlign::Center => num_slack / 2.0,
                ColumnAlign::Right => num_slack,
            };
        let dx = pad + align_in(den_align, inner - d.width);
        out.append(n, nx, -num_shift);
        out.append(d, dx, den_shift);
        out
    }

    /// `\genfrac` and its shorthands: an optional style, rule thickness and
    /// delimiters of TeX's `\delim1` / `\delim2` size (rule 15e).
    async fn genfrac(&self, g: &GenFrac, style: Ms) -> LBox {
        let style = g.style.map_or(style, |level| style.with_level(level));
        let outer = style;
        let style = Ms {
            size: g.size.unwrap_or(style.size),
            color: g.color.or(style.color),
            ..style
        };
        let delimited = g.open.is_some() || g.close.is_some();
        let core = self
            .frac(
                &g.num,
                &g.den,
                style,
                outer,
                g.thickness,
                !delimited,
                (g.num_align, g.den_align),
            )
            .await;
        if !delimited {
            return core;
        }
        self.delimit_frac(g, core, style, outer)
    }

    /// The fraction `core` of `g` between its delimiters, in `style` (with
    /// the fraction's size and color) and `outer`.
    fn delimit_frac(&self, g: &GenFrac, core: LBox, style: Ms, outer: Ms) -> LBox {
        let target = if style.is_display() { 2.39 } else { 1.01 } * self.scale(style);
        let mut out = LBox::default();
        // The left delimiter comes before the numerator's \color, the
        // right one after it.
        for b in [
            self.delimiter(g.open, target, style).painted(outer),
            core,
            self.delimiter(g.close, target, style).painted(style),
        ] {
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    async fn sqrt(&self, body: &Node, degree: Option<&Node>, style: Ms) -> LBox {
        // Rule 11: the radicand is set in the cramped style.
        let inner = self.node(body, style.cramp()).await;
        self.radical(inner, degree, style).await
    }

    /// [`Ctx::sqrt`] around a radicand already laid out.
    async fn radical(&self, inner: LBox, degree: Option<&Node>, style: Ms) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let t = c.radical_rule_thickness * s;
        let gap = if style.is_display() {
            c.radical_display_style_vertical_gap
        } else {
            c.radical_vertical_gap
        } * s;

        let needed = inner.ascent + inner.descent + gap + t;
        let radical = self.stretch('√', needed, s);
        // Extra height of the surd is split evenly above and below the body.
        let gap = gap + ((radical.ascent + radical.descent) - needed).max(0.0) / 2.0;
        let rule_top = inner.ascent + gap + t;
        // Align the top of the surd with the top of the overbar.
        let lift = rule_top - radical.ascent;
        let surd_w = radical.width;

        let mut out = LBox {
            width: surd_w + inner.width,
            ascent: rule_top + c.radical_extra_ascender * s,
            descent: inner.descent.max(radical.descent - lift),
            italic: 0.0,
            ink: (surd_w, surd_w + inner.width),
            ink_v: (-rule_top, -rule_top + t),
            parts: vec![Part::Item(Item::Rule(Rule {
                x: surd_w,
                y: -rule_top,
                width: inner.width,
                height: t,
                color: None,
            }))],
            drawn: 1,
        };
        out.append(radical, 0.0, -lift);
        out.append(inner, surd_w, 0.0);

        let Some(degree) = degree else {
            return out;
        };
        // The degree, in scriptscript style, kerned before and (negatively)
        // after, as plain TeX's `\root` sets it (`\r@@t`, which unicode-math
        // gives OpenType's constants): its baseline raised by a percentage
        // (plain TeX's .6) of the radical's height less its depth.
        let deg = self
            .node(degree, style.with_level(Style::ScriptScript))
            .await;
        let before = c.radical_kern_before_degree * s;
        let after = c.radical_kern_after_degree * s;
        let up = c.radical_degree_bottom_raise * (out.ascent - out.descent);
        let radical_x = (before + deg.width + after).max(0.0);
        let mut root = LBox {
            width: radical_x + out.width,
            ascent: out.ascent.max(up + deg.ascent),
            descent: out.descent,
            ..LBox::default()
        };
        root.append(deg, before, -up);
        root.append(out, radical_x, 0.0);
        root
    }

    /// An accent over `body` (rule 12): the nucleus is cramped, the accent's
    /// attachment point is aligned with the base's (so accents on italic
    /// letters lean right), and it is raised by however much the base is
    /// taller than AccentBaseHeight.
    async fn accent(&self, accent: char, body: &Node, stretchy: bool, style: Ms) -> LBox {
        let s = self.scale(style);
        // A styled character (html's `\style` of color) is a character.
        let character = match body.unstyled() {
            Node::Symbol { ch, .. } if style_color(body).is_some() => Some(*ch),
            _ => None,
        };
        let (base, base_attach) = match character {
            Some(ch) => {
                // TeX's clean_box keeps the character's italic correction in
                // its width (rule 17); the attachment comes from the glyph.
                let b = self.node(body, style.cramp()).await;
                let attach = self
                    .metrics(ch, style)
                    .map_or(b.width / 2.0, |m| m.accent_attachment() * s);
                (b, attach)
            }
            None => {
                let b = self.node(body, style.cramp()).await;
                let attach = self.accent_attachment(body, style).unwrap_or(b.width / 2.0);
                (b, attach)
            }
        };
        let (base_width, base_ascent) = (base.width, base.ascent);
        let mut out = LBox {
            width: base.width,
            ascent: base.ascent,
            descent: base.descent,
            italic: base.italic,
            ..LBox::default()
        };
        out.append(base, 0.0, 0.0);
        self.put_accent(
            &mut out,
            accent,
            stretchy,
            base_width,
            base_ascent,
            base_attach,
            style,
        );
        out
    }

    /// Where an accent goes on an accented character (`\hat{\hat a}`): at
    /// the character's own attachment point, as XeTeX takes it through any
    /// number of accents (`compute_ot_math_accent_pos`, which looks at the
    /// first atom of a group).
    fn accent_attachment(&self, body: &Node, style: Ms) -> Option<f32> {
        let mut body = body;
        loop {
            let first = match body.unstyled() {
                Node::Row(nodes, _) => nodes.first()?,
                _ => body,
            };
            let Node::Accent { body: inner, .. } = first.unstyled() else {
                return None;
            };
            if let Node::Symbol { ch, .. } = inner.unstyled()
                && style_color(inner).is_some()
            {
                return self
                    .metrics(*ch, style)
                    .map(|m| m.accent_attachment() * self.scale(style));
            }
            body = inner;
        }
    }

    /// Puts `accent` into `out` over a base `base_width` wide and
    /// `base_ascent` tall whose attachment point is `base_attach`.
    #[allow(clippy::too_many_arguments)]
    fn put_accent(
        &self,
        out: &mut LBox,
        accent: char,
        stretchy: bool,
        base_width: f32,
        base_ascent: f32,
        base_attach: f32,
        style: Ms,
    ) {
        let s = self.scale(style);
        let accent = if stretchy && self.font.horizontal_assembly(accent).is_none() {
            // Rule 12: a wide accent made of fixed sizes (\widehat,
            // \widetilde) takes the widest variant that is not wider than
            // the base, so it never overhangs it.
            let variants = self.font.horizontal_variants(accent);
            let width = |m: &GlyphMetrics| (m.ink_right - m.ink_left) * s;
            match variants
                .iter()
                .rev()
                .find(|m| width(m) <= base_width)
                .or(variants.first())
            {
                Some(m) => Stretched::glyph(self.glyph_box(*m, accent, s), m, s),
                None => self.stretch_horizontal(accent, base_width, s),
            }
        } else if stretchy {
            // Arrows can be assembled to exactly the base's width.
            self.stretch_horizontal(accent, base_width, s)
        } else {
            match self.font.glyph(accent) {
                Some(m) => Stretched::glyph(self.glyph_box(m, accent, s), &m, s),
                None => Stretched::default(),
            }
        };
        let lift = (base_ascent - self.c.accent_base_height * s).max(0.0);
        out.ascent = out.ascent.max(lift + accent.top);
        out.append(accent.b, base_attach - accent.attach, -lift);
    }

    /// Scripts on an accented single character (tex.web §742): they attach to
    /// the character as if it had no accent, and the accent then goes over the
    /// character, so neither the accent nor the character's italic correction
    /// moves the scripts.
    async fn accented_char_scripts(
        &self,
        (accent, ch, stretchy): (char, char, bool),
        sup: Option<&Node>,
        sub: Option<&Node>,
        (color, accent_color): (Option<Color>, Option<Color>),
        style: Ms,
    ) -> LBox {
        let s = self.scale(style);
        let mut glyph = self.glyph(ch, style);
        if let Some(color) = color {
            glyph.paint(color);
        }
        let (width, ascent) = (glyph.width, glyph.ascent);
        let attach = self
            .metrics(ch, style)
            .map_or(width / 2.0, |m| m.accent_attachment() * s);
        let mut out = self
            .attach_scripts(glyph, true, false, sup, sub, style)
            .await;
        let accent_from = out.parts.len();
        self.put_accent(&mut out, accent, stretchy, width, ascent, attach, style);
        if let Some(color) = accent_color {
            // The accent's parts, colored as one.
            let accent = out.parts.split_off(accent_from);
            out.parts.push(Part::Group(Rc::new(Group {
                dx: 0.0,
                dy: 0.0,
                color: Some(color),
                parts: accent,
            })));
        }
        out
    }

    /// `\overline` (rule 9): the body is cramped; a rule a gap above it.
    async fn overline(&self, body: &Node, style: Ms) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let inner = self.node(body, style.cramp()).await;
        let t = c.overbar_rule_thickness * s;
        let rule_top = inner.ascent + c.overbar_vertical_gap * s + t;
        let mut out = LBox {
            width: inner.width,
            ascent: rule_top + c.overbar_extra_ascender * s,
            descent: inner.descent,
            italic: 0.0,
            ink: (0.0, inner.width),
            ink_v: (-rule_top, -rule_top + t),
            parts: vec![Part::Item(Item::Rule(Rule {
                x: 0.0,
                y: -rule_top,
                width: inner.width,
                height: t,
                color: None,
            }))],
            drawn: 1,
        };
        out.append(inner, 0.0, 0.0);
        out
    }

    /// `\underline` (rule 10): a rule a gap below the body.
    async fn underline(&self, body: &Node, style: Ms) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let inner = self.node(body, style).await;
        let t = c.underbar_rule_thickness * s;
        let rule_top = inner.descent + c.underbar_vertical_gap * s;
        let mut out = LBox {
            width: inner.width,
            ascent: inner.ascent,
            descent: rule_top + t + c.underbar_extra_descender * s,
            italic: 0.0,
            ink: (0.0, inner.width),
            ink_v: (rule_top, rule_top + t),
            parts: vec![Part::Item(Item::Rule(Rule {
                x: 0.0,
                y: rule_top,
                width: inner.width,
                height: t,
                color: None,
            }))],
            drawn: 1,
        };
        out.append(inner, 0.0, 0.0);
        out
    }

    /// `\overbrace` / `\underbrace`: a horizontal brace stretched to the
    /// body's width, a StretchStack gap away from it.
    /// Braces and parens stand a stretch-stack gap from the body; arrows
    /// (`\underrightarrow`, not limits) touch it, as amsmath's
    /// `\nointerlineskip`.
    async fn brace(&self, body: &Node, over: bool, ch: char, limits: bool, style: Ms) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let base = self.node(body, style).await;
        let brace = self.stretch_horizontal(ch, base.width, s);
        let brace_w = brace.b.ink.1 - brace.b.ink.0;
        let width = base.width.max(brace_w);
        let brace_x = (width - brace_w) / 2.0 - brace.b.ink.0;
        let base_x = (width - base.width) / 2.0;
        let mut out = LBox {
            width,
            ascent: base.ascent,
            descent: base.descent,
            ..LBox::default()
        };
        out.append(base, base_x, 0.0);
        if over {
            // The brace's ink bottom a gap above the body.
            let gap = if limits {
                c.stretch_stack_gap_below_min * s
            } else {
                0.0
            };
            let lift = out.ascent + gap - brace.bottom;
            out.ascent = out.ascent.max(lift + brace.top);
            out.append(brace.b, brace_x, -lift);
        } else {
            // The brace's ink top a gap below the body.
            let gap = if limits {
                c.stretch_stack_gap_above_min * s
            } else {
                0.0
            };
            let drop = out.descent + gap + brace.top;
            out.descent = out.descent.max(drop - brace.bottom);
            out.append(brace.b, brace_x, drop);
        }
        out
    }

    /// amsmath's `\ext@arrow`: the arrow stretched to its script-style
    /// labels (each measured with `kerns[2]` mu before and `kerns[3]` after),
    /// which are set above and below it as limits with `kerns[0]` and
    /// `kerns[1]` mu around them.
    async fn xarrow(
        &self,
        (ch, natural_ch, least): (char, char, f32),
        over: Option<&Rc<Node>>,
        under: Option<&Rc<Node>>,
        (kerns, under_kerns): ([u16; 4], [u16; 4]),
        style: Ms,
    ) -> LBox {
        // Matches, not `Option::map`, whose frames would be on the stack
        // while the labels are laid out.
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let over = match over {
            Some(n) => Some(self.xarrow_label(n, kerns, style.sup(), style).await),
            None => None,
        };
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let under = match under {
            Some(n) => Some(self.xarrow_label(n, under_kerns, style.sub(), style).await),
            None => None,
        };
        self.xarrow_box((ch, natural_ch, least), over, under, style)
    }

    /// A label `n` of an extensible arrow in `style`, set in `at`: the box,
    /// `k[0]` and `k[1]` mu before and after it, and its width as measured
    /// with `k[2]` and `k[3]` mu instead, in \scriptstyle wherever the
    /// arrow is, as amsmath's \ext@arrow measures it.
    async fn xarrow_label(&self, n: &Rc<Node>, k: [u16; 4], at: Ms, style: Ms) -> (LBox, f32) {
        let label_style = Ms {
            level: Style::Script,
            cramped: style.cramped,
            size: style.size,
            color: style.color,
        };
        let width = self.arrow_label_width(n, label_style).await;
        let scale = self.scale(at);
        // Copied from the label kept, only once.
        let padded = self
            .with_arrow_label(n, at, |b| pad_label(b, k, scale))
            .await;
        let measured = width + (f32::from(k[2]) + f32::from(k[3])) / 18.0 * self.scale(label_style);
        (padded.painted(at), measured)
    }

    /// The arrow `ch` (at least `natural_ch` and `least` wide) of the laid
    /// out labels `over` and `under` with their measured widths, in
    /// `style`.
    fn xarrow_box(
        &self,
        (ch, natural_ch, least): (char, char, f32),
        over: Option<(LBox, f32)>,
        under: Option<(LBox, f32)>,
        style: Ms,
    ) -> LBox {
        let s = self.scale(style);
        let natural_ch = mhchem::natural(natural_ch).unwrap_or(natural_ch);
        let natural = self.font.glyph(natural_ch).map_or(0.0, |m| m.advance * s);
        let width = natural
            .max(least)
            .max(over.as_ref().map_or(0.0, |l| l.1))
            .max(under.as_ref().map_or(0.0, |l| l.1));
        let arrow = match self.mhchem_stretched(ch, width, s) {
            Some(arrow) => arrow,
            None => self.stretch_horizontal(ch, width, s).b,
        };
        let mut op = LBox {
            width,
            ascent: arrow.ascent,
            descent: arrow.descent,
            ..LBox::default()
        };
        let x = (width - arrow.width) / 2.0;
        op.append(arrow, x, 0.0);
        self.place_limits(op, over.map(|l| l.0), under.map(|l| l.0), style)
    }

    /// `f` of the label `n` of an extensible arrow, laid out in `style`,
    /// once.
    ///
    /// A label is laid out in \scriptstyle to measure it and where it goes,
    /// which in a script is \scriptscriptstyle: laid out again each time,
    /// the labels of nested arrows would be laid out twice as often at
    /// each level. Both styles of each are laid out once.
    async fn with_arrow_label<T>(&self, n: &Rc<Node>, style: Ms, f: impl FnOnce(&LBox) -> T) -> T {
        // `f` lays nothing out: the labels can stay borrowed.
        let mut f = Some(f);
        if let Some(t) = self.known_label(n, style, |b| (f.take().expect("unused"))(b)) {
            return t;
        }
        let b = self.node(n, style).await;
        let t = (f.take().expect("unused"))(&b);
        self.remember_label(n, style, b);
        t
    }

    /// The width of the label `n` of an extensible arrow in `style` (see
    /// [`Ctx::with_arrow_label`]).
    async fn arrow_label_width(&self, n: &Rc<Node>, style: Ms) -> f32 {
        if let Some(width) = self.known_label(n, style, |b| b.width) {
            return width;
        }
        let b = self.node(n, style).await;
        let width = b.width;
        self.remember_label(n, style, b);
        width
    }

    /// `f` of the box of the arrow label `n` in `style`, if laid out. The
    /// labels are kept by their `Rc`, which the cache holds: no other node
    /// is at that address while it is there.
    fn known_label<T>(&self, n: &Rc<Node>, style: Ms, f: impl FnOnce(&LBox) -> T) -> Option<T> {
        let key: *const Node = Rc::as_ptr(n);
        let in_reference = self.in_reference.get();
        let labels = self.arrow_labels.borrow();
        let (.., b) = labels
            .get(&key)?
            .iter()
            .find(|(_, s, r, _)| *s == style && *r == in_reference)?;
        Some(f(b))
    }

    /// Keeps `b`, the arrow label `n` laid out in `style`.
    fn remember_label(&self, n: &Rc<Node>, style: Ms, b: LBox) {
        let key: *const Node = Rc::as_ptr(n);
        let mut labels = self.arrow_labels.borrow_mut();
        labels
            .entry(key)
            .or_default()
            .push((Rc::clone(n), style, self.in_reference.get(), b));
    }

    /// `\fbox`, `\boxed`, `\framebox`, `\makebox`.
    async fn frame(
        &self,
        body: &Node,
        (padding, rule): (Length, Length),
        width: Option<Length>,
        align: ColumnAlign,
        (background, rule_color, rule_style): (Option<Color>, Option<Color>, LineStyle),
        style: Ms,
    ) -> LBox {
        let inner = self.node(body, style).await;
        self.frame_box(
            inner,
            (padding, rule),
            width,
            align,
            (background, rule_color, rule_style),
            style,
        )
    }

    /// [`Ctx::frame`] of a body already laid out.
    fn frame_box(
        &self,
        inner: LBox,
        (padding, rule): (Length, Length),
        width: Option<Length>,
        align: ColumnAlign,
        (background, rule_color, rule_style): (Option<Color>, Option<Color>, LineStyle),
        style: Ms,
    ) -> LBox {
        let (p, r) = (self.length(padding, style), self.length(rule, style));
        let w = width.map_or(inner.width, |w| self.length(w, style));
        let total = w + 2.0 * (p + r);
        let (ascent, descent) = (inner.ascent + p + r, inner.descent + p + r);
        let mut out = LBox {
            width: total,
            ascent,
            descent,
            ..LBox::default()
        };
        if let Some(color) = background {
            // \colorbox: the color inside the rules, behind the body.
            out.ink = (0.0, total);
            out.ink_v = (-ascent, descent);
            out.push(Item::Rule(Rule {
                x: r,
                y: -ascent + r,
                width: total - 2.0 * r,
                height: ascent + descent - 2.0 * r,
                color: Some(color),
            }));
        }
        if r > 0.0 {
            out.ink = (0.0, total);
            out.ink_v = (-ascent, descent);
            // Top and bottom across, sides down; dashed sides as arydshln
            // dashes them.
            for (x, y, along, horizontal) in [
                (0.0, -ascent, total, true),
                (0.0, descent - r, total, true),
                (0.0, -ascent, ascent + descent, false),
                (total - r, -ascent, ascent + descent, false),
            ] {
                let start = if horizontal { x } else { y };
                dashes(&mut out, rule_style, start, along, |out, from, len| {
                    let (rx, ry, rw, rh) = if horizontal {
                        (from, y, len, r)
                    } else {
                        (x, from, r, len)
                    };
                    out.push(Item::Rule(Rule {
                        x: rx,
                        y: ry,
                        width: rw,
                        height: rh,
                        color: rule_color,
                    }));
                });
            }
        }
        let slack = w - inner.width;
        let dx = match align {
            ColumnAlign::Left => 0.0,
            ColumnAlign::Center => slack / 2.0,
            ColumnAlign::Right => slack,
        };
        out.append(inner, r + p + dx, 0.0);
        out
    }

    /// mathtools' `\overbracket` and `\underbracket`.
    async fn bracket(
        &self,
        body: &Node,
        over: bool,
        (thickness, height): (Length, Length),
        style: Ms,
    ) -> LBox {
        // mathtools: the body in display style, .2 x-height
        // (cmsy10's) from the bracket.
        let b = self.node(body, style.with_level(Style::Display)).await;
        let (t, h) = (self.length(thickness, style), self.length(height, style));
        let gap = 0.2 * CMSY_XHEIGHT * style.size;
        let w = b.width;
        let mut out = LBox {
            width: w,
            ascent: b.ascent,
            descent: b.descent,
            ..LBox::default()
        };
        // The line, and the ends t wide reaching h past it.
        let (line_y, end_y, end_h) = if over {
            let top = b.ascent + gap + h + t;
            out.ascent = top;
            (-top, -top, t + h)
        } else {
            let bottom = b.descent + gap + h + t;
            out.descent = bottom;
            (bottom - t, bottom - t - h, t + h)
        };
        out.append(b, 0.0, 0.0);
        if w > 0.0 {
            let top = line_y.min(end_y);
            out.ink = (out.ink.0.min(0.0), out.ink.1.max(w));
            out.ink_v = (
                out.ink_v.0.min(top),
                out.ink_v.1.max((line_y + t).max(end_y + end_h)),
            );
            for (x, y, width, height) in [
                (0.0, line_y, w, t),
                (0.0, end_y, t.min(w), end_h),
                ((w - t).max(0.0), end_y, t.min(w), end_h),
            ] {
                out.push(Item::Rule(Rule {
                    x,
                    y,
                    width,
                    height,
                    color: None,
                }));
            }
        }
        out
    }

    /// [`Node::PreScripts`] before an atom laid out as `arg` (without one,
    /// of no height). As mathtools measures them: both in the style a step
    /// down, uncramped (`\scriptstyle` in display and text style,
    /// `\scriptscriptstyle` below), each once.
    async fn prescripts(&self, parts: &[Node; 2], arg: Option<(f32, f32)>, style: Ms) -> LBox {
        let script = style.with_level(style.sup().level);
        let sup = self.node(&parts[0], script).await;
        let sub = self.node(&parts[1], script).await;
        self.prescript_box(sup, sub, arg, style)
    }

    /// [`Ctx::prescripts`] of the laid out scripts `sup` and `sub` (kept out
    /// of it, whose frame is on the stack while they are laid out).
    fn prescript_box(&self, sup: LBox, sub: LBox, arg: Option<(f32, f32)>, style: Ms) -> LBox {
        let width = sup.width.max(sub.width);
        let right = |b: LBox| {
            let mut out = LBox {
                width,
                ascent: b.ascent,
                descent: b.descent,
                ..LBox::default()
            };
            let x = align_in(ColumnAlign::Right, width - b.width);
            out.append(b, x, 0.0);
            out
        };
        // `\mathopen{\vphantom{arg}}`.
        let (ascent, descent) = arg.unwrap_or_default();
        let base = LBox {
            ascent,
            descent,
            ..LBox::default()
        };
        self.attach_script_boxes(
            base,
            false,
            false,
            Some(right(sup)),
            Some(right(sub)),
            style,
        )
    }

    /// mathtools' `\adjustlimits`: of the two operators, the one less deep
    /// in display style gets the other's depth (`\vphantom`), and its limit
    /// the other limit's height, itself smashed at the top; both limits
    /// cramped in script style. Their baselines then meet.
    async fn adjust_limits(&self, parts: &Rc<AdjustedLimits>, style: Ms) -> LBox {
        if let Some(b) = self.known_adjusted(parts, style) {
            return b;
        }
        let b = self.adjust_limits_in(parts, style).await;
        self.remember_adjusted(parts, style, &b);
        b
    }

    /// Keeps `b`, the `\adjustlimits` `parts` laid out in `style`.
    fn remember_adjusted(&self, parts: &Rc<AdjustedLimits>, style: Ms, b: &LBox) {
        let in_reference = self.in_reference.get();
        self.adjusted
            .borrow_mut()
            .push((Rc::clone(parts), style, in_reference, b.clone()));
    }

    /// The `\adjustlimits` `parts` laid out in `style` already, if they are.
    fn known_adjusted(&self, parts: &Rc<AdjustedLimits>, style: Ms) -> Option<LBox> {
        let in_reference = self.in_reference.get();
        self.adjusted.borrow().iter().find_map(|(p, s, r, b)| {
            (Rc::ptr_eq(p, parts) && *s == style && *r == in_reference).then(|| b.clone())
        })
    }

    /// [`Ctx::adjust_limits`], made.
    async fn adjust_limits_in(&self, adjusted_limits: &AdjustedLimits, style: Ms) -> LBox {
        let [op1, _, op2, _] = &adjusted_limits.parts;
        let first_deeper =
            self.display_depth(op1, style).await > self.display_depth(op2, style).await;
        self.node(&adjusted_row(adjusted_limits, first_deeper), style)
            .await
    }

    /// The depth of `n` in display style, set in `style`.
    async fn display_depth(&self, n: &Node, style: Ms) -> f32 {
        let display = Node::Row(
            vec![Node::StyleSwitch(Style::Display, Span::NONE), n.clone()],
            Span::NONE,
        );
        self.node(&display, style).await.descent
    }

    /// MathJax's `\centerOver`: the base, then `over` in a box of no
    /// width, centered on the base.
    async fn center_over(&self, base: &Node, over: &Node, style: Ms) -> LBox {
        // MathJax's \centerOver: the base, then `over` in a box of
        // no width, centered on the base.
        let b = self.node(base, style).await;
        let o = self.node(over, style).await;
        let mut out = LBox {
            width: b.width,
            ascent: b.ascent.max(o.ascent),
            descent: b.descent.max(o.descent),
            ..LBox::default()
        };
        let x = (b.width - o.width) / 2.0;
        out.append(b, 0.0, 0.0);
        out.append(o, x, 0.0);
        out
    }

    /// `\cancel`, `\bcancel`, `\xcancel` as cancel.sty draws them
    /// (`\@cancel`, `\@can@slash`): a `\line` of a slope chosen from the
    /// box's shape, centered on it, as wide as the box plus 2pt if the box
    /// is wider than tall, as tall as it plus 2pt otherwise (at least
    /// 8pt). The width and depth stay the box's; the height is the line's
    /// top (the first row of `\ooalign`).
    async fn cancel(&self, strike: Strike, body: &Node, line_width: f32, style: Ms) -> LBox {
        let b = self.node(body, style).await;
        let (w, h, d) = (b.width, b.ascent, b.descent);
        let mut dimen = w.max(2.0 * PT);
        let mut th = (h + d).max(6.0 * PT);
        let ((x, y), extent) = if th < dimen {
            // Wide.
            dimen = dimen.max(8.0 * PT);
            let n = case(5.0 * th / dimen);
            dimen += 2.0 * PT;
            (
                [(6.0, 1.0), (4.0, 1.0), (2.0, 1.0), (4.0, 3.0), (1.0, 1.0)][n],
                dimen,
            )
        } else {
            // Tall.
            th = th.max(8.0 * PT) + 2.0 * PT;
            let n = case(5.0 * dimen / th);
            (
                [(1.0, 6.0), (1.0, 4.0), (1.0, 2.0), (3.0, 4.0), (1.0, 1.0)][n],
                [0.16, 0.25, 0.5, 0.75, 1.0][n] * th,
            )
        };
        let rise = extent * y / x;
        let (cx, cy) = (w / 2.0, (h - d) / 2.0);
        let mut out = LBox {
            width: w,
            ascent: cy + rise / 2.0,
            descent: d,
            ..LBox::default()
        };
        out.append(b, 0.0, 0.0);
        let (left, right) = (cx - extent / 2.0, cx + extent / 2.0);
        let (bottom, top) = (cy - rise / 2.0, cy + rise / 2.0);
        if matches!(strike, Strike::Up | Strike::Cross) {
            out.push_path(shapes::line((left, bottom), (right, top), line_width));
        }
        if matches!(strike, Strike::Down | Strike::Cross) {
            out.push_path(shapes::line((left, top), (right, bottom), line_width));
        }
        out
    }

    /// `\cancelto{to}{body}` as cancel.sty draws it (`\@cancelto`,
    /// `\canto@vector`, its default `smaller` and `overlap` options): `to`
    /// a style smaller than `body` (text in display), at the head of a
    /// `\vector` of a slope chosen from the body's shape. The vector is a
    /// text-style formula's `\vcenter`, centered on the body, and `to` its
    /// superscript; neither adds width, the height covers both.
    async fn cancel_to(&self, to: &Node, body: &Node, line_width: f32, style: Ms) -> LBox {
        let (to_level, body_level) = match style.level {
            Style::Display => (Style::Text, Style::Display),
            Style::Text => (Style::Script, Style::Text),
            Style::Script => (Style::ScriptScript, Style::Script),
            Style::ScriptScript => (Style::ScriptScript, Style::ScriptScript),
        };
        let b = self.node(body, style.with_level(body_level)).await;
        let (w, h, d) = (b.width, b.ascent, b.descent);
        let mut dimen = w.max(2.0 * PT);
        let mut th = (h + d).max(4.0 * PT);
        // The label's offsets and the vector's slope, its horizontal
        // extent, and how far right of the line's start it begins.
        let (digits, extent, start) = if th < dimen {
            // Wide.
            let n = case(5.0 * th / dimen);
            dimen += [5.0, 5.0, 4.0, 3.0, 2.0][n] * PT;
            dimen = dimen.max(9.0 * PT) + PT;
            let digits = [
                [5, 4, 4, 1],
                [5, 4, 4, 1],
                [5, 4, 2, 1],
                [4, 4, 4, 3],
                [3, 6, 1, 1],
            ];
            (digits[n], dimen, 3.0 * PT)
        } else {
            // Tall.
            th += 3.0 * PT;
            let n = case(5.0 * dimen / th);
            th += 3.0 * PT;
            let digits = [
                [0, 8, 1, 4],
                [0, 8, 1, 4],
                [1, 8, 1, 2],
                [2, 7, 3, 4],
                [3, 6, 1, 1],
            ];
            (
                digits[n],
                [0.25, 0.25, 0.5, 0.75, 1.0][n] * th,
                [0.8, 0.8, 1.2, 1.5, 2.0][n] * PT,
            )
        };
        let [dx, dy, x, y] = digits.map(|v| v as f32);
        let slope = y / x;
        // The \hbox in the \vcenter: a kern, a \vrule as deep as the
        // line would reach at its left, the \vector.
        let below = start * slope;
        let rise = extent * slope;
        let row_width = start + extent;

        // The label: \kern-1.2pt\kern dx*.5pt, then `to`, in a \vbox of
        // \boxmaxdepth .5pt, raised dy*.5pt.
        let half = 0.5 * PT;
        let label = self.node(to, style.with_level(to_level)).await;
        let lift = (label.descent - half).max(0.0) + dy * half;
        let sup_ascent = (label.ascent + lift).max(0.0);
        let sup_descent = (label.descent - lift).max(0.0);

        // The text-style formula of the first \ooalign row.
        let text = style.with_level(Style::Text);
        let s = self.scale(text);
        let c = self.c;
        let axis = c.axis_height * s;
        let vc_ascent = (below + rise) / 2.0 + axis;
        let shift = (c.superscript_shift_up * s)
            .max(vc_ascent - c.superscript_baseline_drop_max * s)
            .max(sup_descent + c.superscript_bottom_min * s);
        let row_height = vc_ascent.max(shift + sup_ascent);

        // Both rows are raised back so that the body keeps its baseline;
        // the vector is centered on the body.
        let raise = (h - d) / 2.0 - axis;
        let mut out = LBox {
            width: w,
            ascent: row_height + raise,
            descent: d,
            ..LBox::default()
        };
        out.append(b, 0.0, 0.0);
        let x0 = (w - row_width) / 2.0;
        let base_y = (h - d) / 2.0 - (below + rise) / 2.0 + below;
        out.push_path(shapes::vector(
            (x0 + start, base_y),
            (x0 + row_width, base_y + rise),
            line_width,
            PT,
        ));
        let label_x = x0 + row_width - 1.2 * PT + dx * half;
        let label_y = raise + shift + lift;
        out.append(label, label_x, -label_y);
        out
    }

    /// MathJax's `\enclose` as its SVG output draws menclose: each
    /// notation widens the box on the sides it needs
    /// (`getBBoxExtenders`), then draws in the whole box, its strokes made
    /// outlines. Lengths in em follow the style, as MathJax's do.
    async fn enclose(&self, e: &Enclose, style: Ms) -> LBox {
        // The radical: the body under \sqrt (cramped, as TeX sets a
        // radicand), the sign's room added. The body is laid out once.
        let is_radical = e.notations.contains(&Notation::Radical);
        let child_style = if is_radical { style.cramp() } else { style };
        let child = self.node(&e.body, child_style).await;
        self.enclose_box(e, child, style).await
    }

    /// `\enclose`'s notations around its laid out body, `child` (kept out
    /// of [`Ctx::enclose`], whose frame is on the stack while the body is
    /// laid out).
    async fn enclose_box(&self, e: &Enclose, child: LBox, style: Ms) -> LBox {
        use std::f32::consts::{FRAC_PI_2, PI};
        let s = self.scale(style);
        let p = e.padding.map_or(0.2 * s, |l| self.length(l, style));
        let t = e.thickness.map_or(0.067 * s, |l| self.length(l, style));
        let [ax, ay, adx] = e.arrowhead;
        let is_radical = e.notations.contains(&Notation::Radical);
        let (cw, ch, cd) = (child.width, child.ascent, child.descent);
        let (child, radical) = if is_radical {
            (None, Some(self.radical(child, None, style).await))
        } else {
            (Some(child), None)
        };
        let arrow_head = p.max(t * (ax + adx + 1.0));
        let arrow_hd = |trbl: [f32; 4]| {
            let v = (t * ay - (ch + cd) / 2.0).max(0.0);
            [v, trbl[1], v, trbl[3]]
        };
        let arrow_w = |trbl: [f32; 4]| {
            let v = (t * ay - cw / 2.0).max(0.0);
            [trbl[0], v, trbl[2], v]
        };
        // MathJax's diagonal arrows' room (CommonDiagonalArrow).
        let diagonal = || {
            let r = t * (ax + adx.max(1.0));
            let hd = ch + cd;
            let len = hd.hypot(cw).max(f32::EPSILON);
            let x = p.max(r * cw / len);
            let y = p.max(r * hd / len);
            let a = (hd + 2.0 * y).atan2(cw + 2.0 * x);
            let (b, ar) = (ay.atan2(ax + adx), (ax + adx).hypot(ay));
            let dy = y + if b > a { t * ar * (b - a).sin() } else { 0.0 };
            let dx = x + if b > FRAC_PI_2 - a {
                t * ar * (b + a - FRAC_PI_2).sin()
            } else {
                0.0
            };
            [dy, dx, dy, dx]
        };
        let full = [t + p; 4];
        let mut trbl = [0.0f32; 4];
        for n in &e.notations {
            let ext = match n {
                Notation::Top => [t + p, 0.0, 0.0, 0.0],
                Notation::Right => [0.0, t + p, 0.0, 0.0],
                Notation::Bottom => [0.0, 0.0, t + p, 0.0],
                Notation::Left => [0.0, 0.0, 0.0, t + p],
                Notation::Actuarial => [t + p, t + p, 0.0, 0.0],
                Notation::Madruwb => [0.0, t + p, t + p, 0.0],
                Notation::UpDiagonalStrike
                | Notation::DownDiagonalStrike
                | Notation::Box
                | Notation::RoundedBox
                | Notation::Circle => full,
                Notation::HorizontalStrike => [0.0, p, 0.0, p],
                Notation::VerticalStrike => [p, 0.0, p, 0.0],
                Notation::PhasorAngle => {
                    let q = p / 2.0;
                    [2.0 * q, q, q + t, 3.0 * q + t]
                }
                Notation::LongDiv => [p + t, p, p, 2.0 * p + t / 2.0],
                Notation::Radical => {
                    let r = radical.as_ref().expect("laid out above");
                    [r.ascent - ch, 0.0, r.descent - cd, r.width - cw]
                }
                Notation::UpArrow => arrow_w([arrow_head, 0.0, p, 0.0]),
                Notation::DownArrow => arrow_w([p, 0.0, arrow_head, 0.0]),
                Notation::RightArrow => arrow_hd([0.0, arrow_head, 0.0, p]),
                Notation::LeftArrow => arrow_hd([0.0, p, 0.0, arrow_head]),
                Notation::UpDownArrow => arrow_w([arrow_head, 0.0, arrow_head, 0.0]),
                Notation::LeftRightArrow => arrow_hd([0.0, arrow_head, 0.0, arrow_head]),
                Notation::UpDiagonalArrow
                | Notation::NorthEastArrow
                | Notation::SouthEastArrow
                | Notation::NorthWestArrow
                | Notation::SouthWestArrow
                | Notation::NorthEastSouthWestArrow
                | Notation::NorthWestSouthEastArrow => diagonal(),
            };
            for (a, b) in trbl.iter_mut().zip(ext) {
                *a = a.max(b);
            }
        }
        let [top, right, bottom, left] = trbl;
        let (w, h, d) = (left + cw + right, ch + top, cd + bottom);
        let mut out = LBox {
            width: w,
            ascent: h,
            descent: d,
            ..LBox::default()
        };
        if let Some(r) = radical {
            let x = left - (r.width - cw);
            out.append(r, x, 0.0);
        }
        if let Some(child) = child {
            out.append(child, left, 0.0);
        }

        // Drawing, y up from the baseline. A rule from (x0, y0) to (x1, y1).
        let rule = |out: &mut LBox, x0: f32, y0: f32, x1: f32, y1: f32| {
            out.push_path(shapes::polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]));
        };
        let half = t / 2.0;
        let m = (h - d) / 2.0;
        // The body's center, where the strikes and arrows go (MathJax's
        // getOffset; it moves the arrows there, and its horizontal strike
        // by the same amount the wrong way, which is taken to be a slip).
        let (cx, cy) = (w / 2.0 - (right - left) / 2.0, m + (bottom - top) / 2.0);
        // MathJax's arrow(): a filled outline from -dw to w + dw along y = m,
        // pointing right (both ways if `double`), turned by `angle`
        // (clockwise, as MathJax's angles go) about the box's center and
        // moved by `shift`.
        let arrow = |out: &mut LBox, len: f32, angle: f32, double: bool, shift: (f32, f32)| {
            let dw = (len - w) / 2.0;
            let (x, y, dx) = (t * ax, t * ay, t * adx);
            let tip = (w + dw, m);
            let mut points = vec![tip, (tip.0 - x - dx, m + y), (tip.0 - x, m + half)];
            if double {
                points.extend([
                    (x - dw, m + half),
                    (x - dw + dx, m + y),
                    (-dw, m),
                    (x + dx - dw, m - y),
                    (x - dw, m - half),
                ]);
            } else {
                points.extend([(-dw, m + half), (-dw, m - half)]);
            }
            points.extend([(tip.0 - x, m - half), (tip.0 - x - dx, m - y)]);
            let (sin, cos) = (-angle).sin_cos();
            let (ox, oy) = (w / 2.0, m);
            let points: Vec<_> = points
                .into_iter()
                .map(|(px, py)| {
                    let (rx, ry) = (px - ox, py - oy);
                    (
                        ox + rx * cos - ry * sin + shift.0,
                        oy + rx * sin + ry * cos + shift.1,
                    )
                })
                .collect();
            out.push_path(shapes::polygon(&points));
        };
        let (da, dlen) = ((h + d).atan2(w), w.hypot(h + d));
        for n in &e.notations {
            match n {
                Notation::Top => rule(&mut out, 0.0, h - t, w, h),
                Notation::Right => rule(&mut out, w - t, -d, w, h),
                Notation::Bottom => rule(&mut out, 0.0, -d, w, t - d),
                Notation::Left => rule(&mut out, 0.0, -d, t, h),
                Notation::Actuarial => {
                    rule(&mut out, 0.0, h - t, w, h);
                    rule(&mut out, w - t, -d, w, h);
                }
                Notation::Madruwb => {
                    rule(&mut out, 0.0, -d, w, t - d);
                    rule(&mut out, w - t, -d, w, h);
                }
                Notation::Box => {
                    rule(&mut out, 0.0, h - t, w, h);
                    rule(&mut out, 0.0, -d, w, t - d);
                    rule(&mut out, 0.0, -d, t, h);
                    rule(&mut out, w - t, -d, w, h);
                }
                Notation::UpDiagonalStrike => {
                    out.push_path(shapes::line((half, half - d), (w - half, h - half), t))
                }
                Notation::DownDiagonalStrike => {
                    out.push_path(shapes::line((half, h - half), (w - half, half - d), t))
                }
                Notation::HorizontalStrike => rule(&mut out, 0.0, cy - half, w, cy + half),
                Notation::VerticalStrike => rule(&mut out, cx - half, -d, cx + half, h),
                Notation::RoundedBox => out.push_path(shapes::rounded_rect_ring(
                    half,
                    half - d,
                    w - half,
                    h - half,
                    t + p,
                    t,
                )),
                Notation::Circle => out.push_path(shapes::ellipse_ring(
                    (w / 2.0, m),
                    (w - t) / 2.0,
                    (h + d - t) / 2.0,
                    t,
                )),
                Notation::PhasorAngle => {
                    let hd = h + d;
                    let cos = hd.atan2(1.75 * p).cos();
                    let points = [
                        (w, half - d),
                        (half + cos * half, half - d),
                        (cos * hd + half, hd - d - half),
                    ];
                    out.push_path(shapes::stroke(
                        &[vec![points[0], points[1]], vec![points[1], points[2]]],
                        t,
                        shapes::Join::Miter,
                        true,
                    ));
                }
                Notation::LongDiv => {
                    // An elliptical arc from the bottom left up to the top,
                    // bulging right, its radii (p - t/4, (h+d)/2 - 2t)
                    // scaled up to reach, as SVG scales them; then a line
                    // along the top.
                    let ry = (h + d) / 2.0 - half;
                    let given = ((h + d) / 2.0 - 4.0 * half).abs();
                    let rx = (p - half / 2.0).abs() * if given > 0.0 { ry / given } else { 0.0 };
                    let center = (half, (h - d) / 2.0);
                    const STEPS: usize = 24;
                    let arc: Vec<_> = (0..=STEPS)
                        .map(|k| {
                            let a = -FRAC_PI_2 + PI * k as f32 / STEPS as f32;
                            (center.0 + rx * a.cos(), center.1 + ry * a.sin())
                        })
                        .collect();
                    let top = (w - half, h - half);
                    let end = *arc.last().expect("points");
                    out.push_path(shapes::stroke(
                        &[arc, vec![end, top]],
                        t,
                        shapes::Join::Round,
                        true,
                    ));
                }
                Notation::Radical => {}
                Notation::UpArrow => arrow(&mut out, h + d, -FRAC_PI_2, false, (cx - w / 2.0, 0.0)),
                Notation::DownArrow => {
                    arrow(&mut out, h + d, FRAC_PI_2, false, (cx - w / 2.0, 0.0))
                }
                Notation::RightArrow => arrow(&mut out, w, 0.0, false, (0.0, cy - m)),
                Notation::LeftArrow => arrow(&mut out, w, PI, false, (0.0, cy - m)),
                Notation::UpDownArrow => {
                    arrow(&mut out, h + d, FRAC_PI_2, true, (cx - w / 2.0, 0.0))
                }
                Notation::LeftRightArrow => arrow(&mut out, w, 0.0, true, (0.0, cy - m)),
                Notation::UpDiagonalArrow | Notation::NorthEastArrow => {
                    arrow(&mut out, dlen, -da, false, (0.0, 0.0))
                }
                Notation::SouthEastArrow => arrow(&mut out, dlen, da, false, (0.0, 0.0)),
                Notation::NorthWestArrow => arrow(&mut out, dlen, da - PI, false, (0.0, 0.0)),
                Notation::SouthWestArrow => arrow(&mut out, dlen, PI - da, false, (0.0, 0.0)),
                Notation::NorthEastSouthWestArrow => arrow(&mut out, dlen, -da, true, (0.0, 0.0)),
                Notation::NorthWestSouthEastArrow => arrow(&mut out, dlen, da, true, (0.0, 0.0)),
            }
        }
        out
    }

    /// `\sideset{_a^b}{_c^d}\sum`: the scripts before the operator at the
    /// heights they would have after it, then the operator with its own.
    async fn sideset(&self, set: &crate::ast::SideSet, style: Ms) -> LBox {
        let base = self.node(&set.base, style).await;
        let phantom = LBox {
            ascent: base.ascent,
            descent: base.descent,
            ..LBox::default()
        };
        let pre = if set.pre_sub.is_some() || set.pre_sup.is_some() {
            self.attach_scripts(
                phantom,
                false,
                true,
                set.pre_sup.as_ref(),
                set.pre_sub.as_ref(),
                style,
            )
            .await
        } else {
            LBox::default()
        };
        let post = if set.post_sub.is_some() || set.post_sup.is_some() {
            self.attach_scripts(
                base,
                false,
                true,
                set.post_sup.as_ref(),
                set.post_sub.as_ref(),
                style,
            )
            .await
        } else {
            base
        };
        let mut out = LBox::default();
        for b in [pre, post] {
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    /// Centers a box vertically on the math axis, as TeX does for large
    /// operators and delimiters.
    fn center_on_axis(&self, b: &mut LBox, s: f32) {
        let axis = self.c.axis_height * s;
        b.raise(axis - (b.ascent - b.descent) / 2.0);
    }

    /// The body of an `Operator::Body` (`\mathop{...}`): TeX's rule 13 makes
    /// a single character a large operator, a styled one too (html's
    /// `\style`, decorated after).
    async fn operator_body(&self, body: &Node, style: Ms) -> LBox {
        let &Node::Symbol { ch, .. } = body.unstyled() else {
            return self.node(body, style).await;
        };
        // The styles on the character, outermost first, decorate it from
        // the inside out.
        let mut styled = Vec::new();
        let (mut node, mut at) = (body, style);
        while let Node::Styled { body: inner, .. } = node {
            styled.push((node, at));
            at = styled_style(node, at);
            node = inner;
        }
        let mut b = self.large_operator(ch, at);
        for (n, s) in styled.into_iter().rev() {
            b = self.decorated(b, n, s);
        }
        b
    }

    /// A large operator `ch` (TeX rule 13).
    fn large_operator(&self, ch: char, style: Ms) -> LBox {
        let s = self.scale(style);
        let mut b = if style.is_display() {
            // Display style uses the first size variant that is at
            // least DisplayOperatorMinHeight tall.
            let min = self.c.display_operator_min_height * s;
            let variants = self.font.vertical_variants(ch);
            match variants
                .iter()
                .find(|m| (m.ascent + m.descent) * s >= min)
                .or(variants.last())
            {
                Some(m) => self.glyph_box(*m, ch, s),
                None => self.glyph(ch, style),
            }
        } else {
            self.glyph(ch, style)
        };
        self.center_on_axis(&mut b, s);
        b
    }

    async fn operator(&self, op: &Operator, style: Ms) -> LBox {
        let s = self.scale(style);
        match op {
            Operator::Large(ch) => self.large_operator(*ch, style),
            // TeX rule 13: centered on the axis, without a larger size.
            Operator::Small(ch) => {
                let mut b = self.glyph(*ch, style);
                self.center_on_axis(&mut b, s);
                b
            }
            // TeX rule 13: a single character is a large operator.
            Operator::Body(body) => self.operator_body(body, style).await,
            Operator::Name(name) => {
                // Upright letters, set as one unit without inter-letter spacing.
                let mut out = LBox::default();
                for ch in name.chars() {
                    // `\liminf` is "lim inf" with a thin space, as `\,`.
                    if ch == '\u{2009}' {
                        out.width += 3.0 / 18.0 * s;
                        continue;
                    }
                    let b = self.glyph(ch, style);
                    out.ascent = out.ascent.max(b.ascent);
                    out.descent = out.descent.max(b.descent);
                    let (x, w) = (out.width, b.width);
                    out.append(b, x, 0.0);
                    out.width += w;
                }
                out
            }
        }
    }

    /// Places scripts above and below an operator (TeX rule 13a).
    /// Centers `over` above and `under` below an already built box, as
    /// limits (also used by `\overset`, `\underset` and brace labels).
    async fn limits_box(
        &self,
        op: LBox,
        sup: Option<&Node>,
        sub: Option<&Node>,
        style: Ms,
    ) -> LBox {
        // Matches, not `Option::map`, whose frames would be on the stack
        // while the limits are laid out.
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let sup = match sup {
            Some(n) => Some(self.node(n, style.sup()).await),
            None => None,
        };
        #[allow(clippy::manual_map, reason = "a frame less per level of nesting")]
        let sub = match sub {
            Some(n) => Some(self.node(n, style.sub()).await),
            None => None,
        };
        self.place_limits(op, sup, sub, style)
    }

    /// Places the laid out limits `sup` and `sub` above and below `op`
    /// (kept out of [`Ctx::limits_box`], whose frame is on the stack while
    /// they are laid out).
    fn place_limits(&self, op: LBox, sup: Option<LBox>, sub: Option<LBox>, style: Ms) -> LBox {
        let c = self.c;
        let s = self.scale(style);

        let width = op
            .width
            .max(sup.as_ref().map_or(0.0, |b| b.width))
            .max(sub.as_ref().map_or(0.0, |b| b.width));
        let (op_ascent, op_descent, italic) = (op.ascent, op.descent, op.italic);
        let mut out = LBox {
            width,
            ascent: op_ascent,
            descent: op_descent,
            italic: 0.0,
            ink: (0.0, 0.0),
            ink_v: (0.0, 0.0),
            parts: Vec::new(),
            drawn: 0,
        };
        let op_x = (width - op.width) / 2.0;
        out.append(op, op_x, 0.0);
        // Slanted operators (integrals) shift the upper limit right and the
        // lower limit left by half the italic correction.
        if let Some(b) = sup {
            let rise =
                (c.upper_limit_gap_min * s + b.descent).max(c.upper_limit_baseline_rise_min * s);
            let baseline = op_ascent + rise;
            // Plus TeX's \bigopspacing5 of clear space above the limit
            // (rule 13a), which XeTeX takes from StackGapMin.
            out.ascent = out.ascent.max(baseline + b.ascent + c.stack_gap_min * s);
            let x = (width - b.width) / 2.0 + italic / 2.0;
            out.append(b, x, -baseline);
        }
        if let Some(b) = sub {
            let drop =
                (c.lower_limit_gap_min * s + b.ascent).max(c.lower_limit_baseline_drop_min * s);
            let baseline = op_descent + drop;
            out.descent = out.descent.max(baseline + b.descent + c.stack_gap_min * s);
            let x = (width - b.width) / 2.0 - italic / 2.0;
            out.append(b, x, baseline);
        }
        out
    }

    /// `\left ... \right`: both delimiters cover the body, centered on the
    /// axis (TeX rule 19).
    async fn delimited(
        &self,
        open: Option<char>,
        body: &[Node],
        close: Option<char>,
        style: Ms,
    ) -> LBox {
        // \middle delimiters (possibly with scripts, as in `\middle|_x`) split
        // the body into segments laid out separately.
        // Style switches carry over from one segment to the next.
        let mut segments = Vec::new();
        let mut middle_styles = Vec::new();
        let mut current = style;
        for (i, segment) in body.split(|n| middle_of(n).is_some()).enumerate() {
            if i > 0 {
                middle_styles.push(current);
            }
            let (b, end) = self.row_with_style(segment, current).await;
            segments.push(b);
            current = end;
        }
        self.delimit(open, body, close, (segments, middle_styles, current), style)
            .await
    }

    /// The delimiters `open`, `close` and `body`'s `\middle`s around the
    /// laid out segments of `body` (kept out of [`Ctx::delimited`], whose
    /// frame is on the stack while they are laid out): the segments, the
    /// style at each `\middle` and the style at the end.
    async fn delimit(
        &self,
        open: Option<char>,
        body: &[Node],
        close: Option<char>,
        (segments, middle_styles, current): (Vec<LBox>, Vec<Ms>, Ms),
        style: Ms,
    ) -> LBox {
        let s = self.scale(style);
        let middles: Vec<_> = body.iter().filter_map(middle_of).collect();
        let ascent = segments.iter().map(|b| b.ascent).fold(0.0, f32::max);
        let descent = segments.iter().map(|b| b.descent).fold(0.0, f32::max);
        let axis = self.c.axis_height * s;
        let delta = (ascent - axis).max(descent + axis);
        // \delimiterfactor = 901, \delimitershortfall = 5pt (0.5 em).
        let target = (2.0 * delta * 0.901).max(2.0 * delta - 5.0 * PT);

        let mut pieces = vec![self.delimiter(open, target, style)];
        let mut segments = segments.into_iter();
        pieces.extend(segments.next());
        let middles = middles.into_iter().zip(middle_styles);
        for (((delim, sup, sub), at), segment) in middles.zip(segments) {
            let mut middle = self.delimiter(delim, target, at);
            if sup.is_some() || sub.is_some() {
                middle = self
                    .attach_scripts(middle, false, false, sup, sub, at)
                    .await;
            }
            // With its scripts: all of it takes the color in effect.
            let middle = middle.painted(at);
            pieces.push(middle);
            pieces.push(segment);
        }
        // A \color before it colors it, as it does in TeX.
        pieces.push(self.delimiter(close, target, current).painted(current));

        let mut out = LBox::default();
        for b in pieces {
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    /// Lines stacked in a box `width` wide, on the first line's baseline,
    /// the last's, or centered on the axis of `style`, the style around the
    /// box. They are TeX's \normalbaselines apart at `size`, the font size
    /// at their end, as TeX uses the \baselineskip of a paragraph's end.
    fn stack_lines(
        &self,
        lines: Vec<LBox>,
        width: f32,
        position: Position,
        style: Ms,
        size: f32,
    ) -> LBox {
        let k = size;
        let interline = Interline {
            baselineskip: Interline::NORMAL.baselineskip * k,
            lineskip: Interline::NORMAL.lineskip * k,
            lineskiplimit: Interline::NORMAL.lineskiplimit * k,
        };
        let mut out = LBox {
            width,
            ..LBox::default()
        };
        let mut baseline = 0.0;
        let mut prev_depth: Option<f32> = None;
        for line in lines {
            match prev_depth {
                Some(d) => baseline += interline.distance(d, line.ascent),
                None => out.ascent = line.ascent,
            }
            prev_depth = Some(line.descent);
            out.descent = out.descent.max(baseline + line.descent);
            out.append(line, 0.0, baseline);
        }
        // The lines hang from the first baseline; move to the position.
        let last = baseline;
        let raise = match position {
            Position::Top => 0.0,
            Position::Bottom => last,
            Position::Center => {
                let total = out.ascent + out.descent;
                self.c.axis_height * self.scale(style) + total / 2.0 - out.ascent
            }
        };
        out.raise(raise);
        out
    }

    /// An environment's grid (TeX's `\halign` inside `\vcenter`): columns as
    /// wide as their widest cell, rows at least as tall as a strut, the whole
    /// grid centered on the axis of the surrounding style.
    async fn array(&self, array: &Array, style: Ms) -> LBox {
        self.array_rows(array, style).await.0
    }

    /// The cells of an array, laid out, and the width of each column.
    pub(crate) async fn array_cells(&self, array: &Array, style: Ms) -> (Vec<Vec<LBox>>, Vec<f32>) {
        let cell_style = style.with_level(array.style);
        // Loops, not iterator adapters, whose frames would be on the stack
        // while each cell (which may nest arrays) is laid out.
        let mut cells = Vec::with_capacity(array.rows.len());
        for row in &array.rows {
            let mut boxes = Vec::with_capacity(row.len());
            for cell in row {
                boxes.push(self.node(cell, cell_style).await);
            }
            cells.push(boxes);
        }
        self.column_widths(array, cells, cell_style)
    }

    /// The laid out `cells` of `array` (in `cell_style`) and the width of
    /// each column.
    fn column_widths(
        &self,
        array: &Array,
        cells: Vec<Vec<LBox>>,
        cell_style: Ms,
    ) -> (Vec<Vec<LBox>>, Vec<f32>) {
        let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0f32; columns];
        // `\intertext` lines and cells across columns (`\hdotsfor`) take
        // no part in a column's width.
        for (i, row) in cells.iter().enumerate() {
            if array.intertexts.contains(&i) {
                continue;
            }
            for (j, cell) in row.iter().enumerate() {
                if cell_columns(array, i, j) == 1 {
                    widths[j] = widths[j].max(cell.width);
                }
            }
        }
        if let (Some(min), Some(first)) = (array.min_width, widths.first_mut()) {
            *first = first.max(self.length(min, cell_style));
        }
        // A cell across columns wider than they are widens the last of
        // them, as TeX widens it for a `\span`ned entry.
        let s = self.scale(cell_style);
        for (i, row) in cells.iter().enumerate() {
            for (j, cell) in row.iter().enumerate() {
                let n = cell_columns(array, i, j).min(columns - j);
                if n > 1 {
                    let have = spanned_width(array, &widths, j, n, s);
                    if cell.width > have {
                        widths[j + n - 1] += cell.width - have;
                    }
                }
            }
        }
        (cells, widths)
    }

    /// amsmath's `\hdotsfor` dots (`\hdots@for`) in a cell from `x` on,
    /// `width` wide, `spread` times `\dotsspace@` (1.5mu) around each dot,
    /// on the baseline `y`: `\mkern-a \xleaders\hbox{$\mkern a.\mkern a$}
    /// \hfill \mkern-a` over it, `a` being that space.
    fn dots_for(&self, out: &mut LBox, (x, width, y): (f32, f32, f32), spread: f32, style: Ms) {
        let a = spread * 1.5 / 18.0 * self.scale(style);
        let dot = self.symbol('.', style).painted(style);
        // The leaders' box, and the length they fill.
        let b = 2.0 * a + dot.width;
        let fill = width + 2.0 * a;
        // TeX's leaders draw nothing with a box of no width.
        if b <= 1e-6 || fill < b {
            return;
        }
        let k = (fill / b).floor().min(10_000.0);
        // \xleaders: what is left over, equally before, between and after
        // the boxes.
        let g = (fill - k * b) / (k + 1.0);
        for m in 0..k as usize {
            let at = x - a + g * (m + 1) as f32 + m as f32 * b + a;
            out.append_copy(&dot, at, y);
        }
    }

    /// An array, and where its rows are.
    ///
    /// Rows are spaced by TeX's interline glue (or touch, with struts, as
    /// in LaTeX's arrays), plus `\\[<dimen>]`. Rules follow LaTeX: `\hline`
    /// adds its thickness between two rows (with no interline glue across
    /// it, as after any rule) and spans the whole width; a `|` is centered
    /// on its column boundary and takes no width; rules of a kind repeated
    /// are \doublerulesep apart, center to center.
    pub(crate) async fn array_rows(&self, array: &Array, style: Ms) -> (LBox, Vec<RowExtent>) {
        self.array_rows_with(array, style, &[]).await
    }

    /// An array whose row `i` is at least `mins[i]` high and deep (a tag
    /// beside it).
    pub(crate) async fn array_rows_with(
        &self,
        array: &Array,
        style: Ms,
        mins: &[(f32, f32)],
    ) -> (LBox, Vec<RowExtent>) {
        let (cells, widths) = self.array_cells(array, style).await;
        let (grid, rows) = self.grid(array, style, mins, (cells, widths));
        match &array.sides {
            Some(sides) => (self.beside(sides, grid, style).await, rows),
            None => (grid, rows),
        }
    }

    /// An array's `sides` laid out beside its laid out `grid` (empheq's
    /// `left` and `right`, numcases' left-hand side and brace), on its
    /// baseline.
    async fn beside(&self, sides: &[Node; 2], grid: LBox, style: Ms) -> LBox {
        let (left, right) = self.sides(sides, (grid.ascent, grid.descent), style).await;
        let mut out = LBox {
            width: left.width + grid.width + right.width,
            ascent: grid.ascent.max(left.ascent).max(right.ascent),
            descent: grid.descent.max(left.descent).max(right.descent),
            ..LBox::default()
        };
        let (lw, gw) = (left.width, grid.width);
        out.append(left, 0.0, 0.0);
        out.append(grid, lw, 0.0);
        out.append(right, lw + gw, 0.0);
        out
    }

    /// An array's `sides`, in text style (empheq's `$left ... right$`),
    /// beside a display `extent` high and deep.
    pub(crate) async fn sides(
        &self,
        sides: &[Node; 2],
        extent: (f32, f32),
        style: Ms,
    ) -> (LBox, LBox) {
        let side_style = style.with_level(Style::Text);
        let outer = self.display_extent.replace(Some(extent));
        let left = self.node(&sides[0], side_style).await;
        let right = self.node(&sides[1], side_style).await;
        self.display_extent.set(outer);
        (left, right)
    }

    /// The height of the math axis above the baseline in `style`.
    pub(crate) fn axis(&self, style: Ms) -> f32 {
        self.c.axis_height * self.scale(style)
    }

    /// The width an array's `sides` add to it, in `style`.
    pub(crate) async fn sides_width(&self, array: &Array, style: Ms) -> f32 {
        if array.sides.is_none() {
            return 0.0;
        }
        // Laid out as `beside` lays them out.
        let (cells, widths) = self.array_cells(array, style).await;
        let (grid, _) = self.grid(array, style, &[], (cells, widths));
        let sides = array.sides.as_ref().expect("sides");
        let (left, right) = self.sides(sides, (grid.ascent, grid.descent), style).await;
        left.width + right.width
    }

    /// [`Node::DisplayDelimiter`]: `delim` as tall as the display whose
    /// sides are being laid out (empheq's `\empheqlbrace` and friends,
    /// numcases' brace).
    fn display_delimiter(
        &self,
        delim: Option<char>,
        open: bool,
        numcases: bool,
        style: Ms,
    ) -> LBox {
        let s = self.scale(style);
        let axis = self.c.axis_height * s;
        let (h, d) = self.display_extent.get().unwrap_or((0.0, 0.0));
        if numcases {
            // \hbox to10pt{\hss$\left\lbrace\vcenter to h{\vfil}\,
            // \right.\n@space$\hss}, h at least 1.5em: TeX's
            // \delimiterfactor 901 and \delimitershortfall 5pt.
            let total = (h + d).max(1.5 * style.size);
            let target = (total * 0.901).max(total - 5.0 * PT);
            let brace = self.delimiter(delim, target, style);
            let inner = brace.width + 3.0 / 18.0 * s;
            let width = style.size;
            let mut out = LBox {
                width,
                ascent: brace.ascent.max(total / 2.0 + axis),
                descent: brace.descent.max(total / 2.0 - axis),
                ..LBox::default()
            };
            out.append(brace, (width - inner) / 2.0, 0.0);
            return out;
        }
        // empheq: \left delim\mkern-\thinmuskip\vphantom{display}\right.
        // \kern-\nulldelimiterspace, with \delimiterfactor 950 and
        // \delimitershortfall 1pt (mirrored for a right one).
        let delta = (h - axis).max(d + axis);
        let target = (2.0 * delta * 0.95).max(2.0 * delta - PT);
        let b = self.delimiter(delim, target, style);
        let thin = 3.0 / 18.0 * s;
        let mut out = LBox {
            width: b.width - thin,
            ascent: b.ascent.max(h),
            descent: b.descent.max(d),
            ..LBox::default()
        };
        out.append(b, if open { 0.0 } else { -thin }, 0.0);
        out
    }

    /// The array of the laid out `cells`, with its columns' `widths`, as
    /// [`Ctx::array_rows_with`] makes it (kept apart from it, whose frame
    /// is on the stack while the cells are laid out).
    fn grid(
        &self,
        array: &Array,
        style: Ms,
        mins: &[(f32, f32)],
        (cells, widths): (Vec<Vec<LBox>>, Vec<f32>),
    ) -> (LBox, Vec<RowExtent>) {
        let s = self.scale(style.with_level(array.style));
        let columns = widths.len();
        let gap = |j: usize| {
            array
                .column_gaps
                .get(j)
                .or(array.column_gaps.last())
                .copied()
                .unwrap_or(0.0)
                * s
        };
        let vlines = |j: usize| array.vlines.get(j).map_or(0, Vec::len);
        // The extra width of `n` rules at one boundary.
        let extra = |n: usize| n.saturating_sub(1) as f32 * DOUBLE_RULE_SEP;

        // Columns, and the center of the first rule at each boundary.
        let mut column_x = Vec::with_capacity(columns);
        let mut rule_x = Vec::with_capacity(columns + 1);
        rule_x.push(0.0);
        let mut x = extra(vlines(0)) + array.edge * s;
        for (j, w) in widths.iter().enumerate() {
            if j > 0 {
                let offset = array
                    .rule_offsets
                    .get(j - 1)
                    .map_or(gap(j - 1) / 2.0, |o| o * s);
                rule_x.push(x + offset);
                x += gap(j - 1) + extra(vlines(j));
            }
            column_x.push(x);
            x += w;
        }
        x += array.edge_right.unwrap_or(array.edge) * s;
        rule_x.push(x);
        // The rows' width. `\intertext` lines, at the left edge, take no
        // part in it (amsmath sets them apart from the alignment, which
        // stays centered in the display): a longer one sticks out to the
        // right, in the ink bounds.
        let width = x + extra(vlines(columns));

        // Struts, interline glue and `\\[<dimen>]` follow the font size; the
        // rules (\arrayrulewidth, \doublerulesep) do not, as in LaTeX.
        let size = style.size;
        let strut = (array.strut.0 * size, array.strut.1 * size);
        let interline = Interline {
            baselineskip: array.interline.baselineskip * size,
            lineskip: array.interline.lineskip * size,
            lineskiplimit: array.interline.lineskiplimit * size,
        };
        let extra_gap = |i: usize| {
            let gap = array.extra_gaps.get(i).copied().unwrap_or(0.0);
            if array.absolute_gaps.get(i).copied().unwrap_or(false) {
                gap
            } else {
                gap * size
            }
        };
        // Row heights and depths, at least those of a strut.
        let extents: Vec<(f32, f32)> = cells
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let least = mins
                    .get(i)
                    .map_or(strut, |&(h, d)| (h.max(strut.0), d.max(strut.1)));
                row.iter()
                    .fold(least, |(h, d), c| (h.max(c.ascent), d.max(c.descent)))
            })
            .collect();
        let hlines = |i: usize| array.hlines.get(i).map_or(&[][..], Vec::as_slice);
        let rules_height = |n: usize| {
            if n == 0 { 0.0 } else { RULE_WIDTH + extra(n) }
        };
        // `\mathstrut` rows before and after (plain TeX's `\matrix`).
        let strut = self.glyph('(', style.with_level(Style::Text));
        let (strut_h, strut_d) = (strut.ascent, strut.descent);

        // Baselines and horizontal rules, measured down from the top.
        let mut baselines = Vec::with_capacity(extents.len());
        let mut rules_y = Vec::new();
        let mut v = 0.0;
        for (i, &(h, _)) in extents.iter().enumerate() {
            let lines = hlines(i);
            if i > 0 {
                let (b, d) = (baselines[i - 1], extents[i - 1].1);
                let skip = extra_gap(i - 1);
                if lines.is_empty() {
                    v = b + interline.distance(d, h) + skip;
                    baselines.push(v);
                    continue;
                }
                v = b + d + skip;
            }
            if !lines.is_empty() {
                rules_y.push((v, lines));
                v += rules_height(lines.len());
                baselines.push(v + h);
            } else if array.mathstrut {
                // \mathstrut\crcr\noalign{\kern-\baselineskip}
                let b = v + strut_h;
                baselines.push(b + interline.distance(strut_d, h) - interline.baselineskip);
            } else {
                baselines.push(v + h);
            }
        }
        let n = extents.len();
        let mut bottom = match (n, baselines.last()) {
            (0, _) | (_, None) => 0.0,
            (_, Some(&b)) => {
                let d = extents[n - 1].1;
                if array.mathstrut && hlines(n).is_empty() {
                    b + interline.distance(d, strut_h) + strut_d - interline.baselineskip
                } else {
                    b + d
                }
            }
        };
        if !hlines(n).is_empty() {
            rules_y.push((bottom, hlines(n)));
            bottom += rules_height(hlines(n).len());
        }
        // Negative row spacing (`\\[-2em]`) can move a row above or below
        // its neighbours, so bound the grid by every row.
        let top_edge = baselines
            .iter()
            .zip(&extents)
            .map(|(b, (h, _))| b - h)
            .fold(0.0, f32::min);
        let bottom_edge = baselines
            .iter()
            .zip(&extents)
            .map(|(b, (_, d))| b + d)
            .fold(bottom, f32::max)
            .max(top_edge);
        let total = bottom_edge - top_edge;
        // Distance from the grid's top edge down to the formula baseline.
        let top = match array.position {
            Position::Center => self.c.axis_height * self.scale(style) + total / 2.0,
            Position::Top => baselines.first().map_or(0.0, |b| b - top_edge),
            Position::Bottom => baselines.last().map_or(0.0, |b| b - top_edge),
        };
        let y = |v: f32| v - top_edge - top;

        let mut out = LBox {
            width,
            ascent: top,
            descent: total - top,
            ..LBox::default()
        };
        // colortbl's backgrounds, under everything else: each cell from its
        // column's boundary to the next (its \arraycolsep included, as
        // colortbl's overhang) and over its row's height and depth, with
        // the space a `\\[<dimen>]` adds below it.
        for (i, colors) in array.backgrounds.iter().enumerate().take(baselines.len()) {
            let top = y(baselines[i] - extents[i].0);
            let bottom = y(baselines[i] + extents[i].1 + extra_gap(i).max(0.0));
            for (j, color) in colors.iter().enumerate().take(columns) {
                let Some(color) = color else { continue };
                let (left, right) = (rule_x[j], rule_x[j + 1]);
                // As a box, so that it counts in the ink bounds.
                let mut background = rule(left, top, right - left, bottom - top);
                background.paint(*color);
                out.append(background, 0.0, 0.0);
            }
        }
        for (i, row) in cells.into_iter().enumerate() {
            if array.intertexts.contains(&i) {
                for cell in row {
                    out.append(cell, 0.0, y(baselines[i]));
                }
                continue;
            }
            for (j, cell) in row.into_iter().enumerate() {
                let n = cell_columns(array, i, j).min(columns - j);
                if n > 1 || dots_spread(array, i, j).is_some() {
                    // `\multicolumn{n}c`, its dots filling all the room
                    // what follows them leaves.
                    let room = column_x[j + n - 1] + widths[j + n - 1] - column_x[j];
                    let at = column_x[j] + (room - cell.width).max(0.0);
                    if let Some(spread) = dots_spread(array, i, j) {
                        let cell_style = style.with_level(array.style);
                        let line = (column_x[j], at - column_x[j], y(baselines[i]));
                        self.dots_for(&mut out, line, spread, cell_style);
                    }
                    out.append(cell, at, y(baselines[i]));
                    continue;
                }
                let slack = widths[j] - cell.width;
                let align = array
                    .row_aligns
                    .get(i)
                    .copied()
                    .flatten()
                    .or_else(|| array.columns.get(j).copied())
                    .unwrap_or(ColumnAlign::Center);
                let dx = align_in(align, slack);
                out.append(cell, column_x[j] + dx, y(baselines[i]));
            }
        }
        for (v, lines) in rules_y {
            for (k, line) in lines.iter().enumerate() {
                let top = y(v) + k as f32 * DOUBLE_RULE_SEP;
                dashes(&mut out, *line, 0.0, width, |out, from, len| {
                    out.append(rule(from, top, len, RULE_WIDTH), 0.0, 0.0);
                });
            }
        }
        let (grid_top, grid_bottom) = (y(top_edge), y(bottom_edge));
        // The rows an `\hdotsfor` spans rule `j` in: `\multispan` leaves
        // out the templates of the columns it spans, and with them their
        // rules (array.sty puts a rule in the template of the column before
        // it, the first column's also holding the rule before it).
        let spans: Vec<(usize, usize, (f32, f32))> = (0..baselines.len())
            .flat_map(|i| (0..columns).map(move |j| (i, j)))
            .filter(|&(i, j)| dots_spread(array, i, j).is_some())
            .map(|(i, j)| {
                let n = cell_columns(array, i, j).min(columns - j);
                let rows = (
                    y(baselines[i] - extents[i].0),
                    y(baselines[i] + extents[i].1),
                );
                (j, n, rows)
            })
            .collect();
        for (j, &center) in rule_x.iter().enumerate() {
            let lines = array.vlines.get(j).map_or(&[][..], Vec::as_slice);
            if lines.is_empty() {
                continue;
            }
            // The rule's pieces, from the grid's top to its bottom, but for
            // the rows where a span leaves it out.
            let mut gaps: Vec<(f32, f32)> = spans
                .iter()
                .filter(|&&(start, n, _)| {
                    (start + 1..=start + n).contains(&j) || (j == 0 && start == 0)
                })
                .map(|&(_, _, rows)| rows)
                .collect();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut pieces = Vec::new();
            let mut from = grid_top;
            for (top, bottom) in gaps {
                if top > from {
                    pieces.push((from, top));
                }
                from = from.max(bottom);
            }
            if grid_bottom > from {
                pieces.push((from, grid_bottom));
            }
            for (k, line) in lines.iter().enumerate() {
                let x = center + k as f32 * DOUBLE_RULE_SEP - RULE_WIDTH / 2.0;
                for &(top, bottom) in &pieces {
                    dashes(&mut out, *line, top, bottom - top, |out, from, len| {
                        out.append(rule(x, from, RULE_WIDTH, len), 0.0, 0.0);
                    });
                }
            }
        }
        let rows = baselines
            .iter()
            .zip(&extents)
            .map(|(b, &(ascent, descent))| RowExtent {
                baseline: y(*b),
                ascent,
                descent,
            })
            .collect();
        (out, rows)
    }

    /// A delimiter at least `target` tall, centered on the axis. `None` is
    /// the null delimiter, which is empty space.
    fn delimiter(&self, delim: Option<char>, target: f32, style: Ms) -> LBox {
        let s = self.scale(style);
        match delim {
            None => LBox {
                width: NULL_DELIMITER_SPACE,
                ..LBox::default()
            },
            Some(ch) => {
                let mut b = self.stretch(ch, target, s);
                self.center_on_axis(&mut b, s);
                b
            }
        }
    }

    /// `ch` at least `target` tall: the smallest size variant that fits, else
    /// a glyph assembly, else the largest variant scaled up. The result sits
    /// on the baseline as the glyph does.
    fn stretch(&self, ch: char, target: f32, s: f32) -> LBox {
        let mut candidates = self.font.vertical_variants(ch);
        if candidates.is_empty() {
            candidates.extend(self.font.glyph(ch));
        }
        let height = |m: &GlyphMetrics| (m.ascent + m.descent) * s;
        if let Some(m) = candidates.iter().find(|m| height(m) >= target) {
            return self.glyph_box(*m, ch, s);
        }
        if let Some(assembly) = self.font.vertical_assembly(ch) {
            return self.assemble(&assembly, ch, target, s);
        }
        match candidates.last() {
            Some(m) => {
                let k = (target / height(m).max(f32::EPSILON)).max(1.0);
                self.glyph_box(*m, ch, s * k)
            }
            None => self.glyph_scaled(ch, s),
        }
    }

    /// Stacks glyph parts bottom to top to reach `target` (OpenType
    /// GlyphAssembly): repeat extenders as few times as possible, then spread
    /// the overlaps evenly. The result's bottom is on the baseline.
    fn assemble(&self, assembly: &GlyphAssembly, ch: char, target: f32, s: f32) -> LBox {
        let (seq, overlap) = assembly_plan(assembly, target, s);
        if seq.is_empty() {
            return LBox::default();
        }
        let mut out = LBox::default();
        let mut bottom = 0.0;
        for p in &seq {
            let g = self.glyph_box(p.glyph, ch, s);
            // Put the part's ink bottom at `bottom` above the baseline.
            let lift = bottom + g.descent;
            out.width = out.width.max(g.width);
            out.append(g, 0.0, -lift);
            bottom += p.full_advance * s - overlap;
        }
        out.ascent = bottom + overlap;
        out.descent = 0.0;
        out
    }

    /// `ch` at least `target` wide: the narrowest horizontal variant that
    /// fits, else a horizontal glyph assembly, else the widest variant.
    fn stretch_horizontal(&self, ch: char, target: f32, s: f32) -> Stretched {
        let mut candidates = self.font.horizontal_variants(ch);
        if candidates.is_empty() {
            candidates.extend(self.font.glyph(ch));
        }
        let width = |m: &GlyphMetrics| (m.ink_right - m.ink_left) * s;
        let pick = |m: &GlyphMetrics| Stretched::glyph(self.glyph_box(*m, ch, s), m, s);
        if let Some(m) = candidates.iter().find(|m| width(m) >= target) {
            return pick(m);
        }
        if let Some(assembly) = self.font.horizontal_assembly(ch) {
            let (seq, overlap) = assembly_plan(&assembly, target, s);
            let mut out = LBox::default();
            let (mut bottom, mut top) = (f32::INFINITY, f32::NEG_INFINITY);
            let mut x = 0.0;
            for p in &seq {
                let g = self.glyph_box(p.glyph, ch, s);
                bottom = bottom.min(p.glyph.ink_bottom * s);
                top = top.max(p.glyph.ink_top * s);
                out.ascent = out.ascent.max(g.ascent);
                out.descent = out.descent.max(g.descent);
                // Put the part's ink left edge at `x`.
                let dx = x - g.ink.0;
                out.append(g, dx, 0.0);
                x += p.full_advance * s - overlap;
            }
            out.width = x + overlap;
            let attach = (out.ink.0 + out.ink.1) / 2.0;
            return Stretched {
                b: out,
                attach,
                bottom: bottom.min(top),
                top: top.max(bottom),
            };
        }
        candidates.last().map(pick).unwrap_or_default()
    }
}

/// A `\middle` delimiter, possibly with scripts (`\middle|_x`): the
/// delimiter and its superscript and subscript.
type Middle<'a> = (Option<char>, Option<&'a Node>, Option<&'a Node>);

fn middle_of(n: &Node) -> Option<Middle<'_>> {
    match n {
        Node::Middle(delim, _) => Some((*delim, None, None)),
        Node::Scripts { base, sup, sub, .. } => match base.as_ref() {
            Node::Middle(delim, _) => Some((*delim, sup.as_deref(), sub.as_deref())),
            _ => None,
        },
        _ => None,
    }
}

/// A glyph or assembly built to a size, with what accents and braces need
/// to place it: the accent attachment point and the ink's vertical extent
/// (upwards from its baseline, not clamped there).
#[derive(Default)]
struct Stretched {
    b: LBox,
    attach: f32,
    bottom: f32,
    top: f32,
}

impl Stretched {
    fn glyph(b: LBox, m: &GlyphMetrics, s: f32) -> Stretched {
        Stretched {
            b,
            attach: m.accent_attachment() * s,
            bottom: m.ink_bottom * s,
            top: m.ink_top * s,
        }
    }
}

/// Plans a glyph assembly reaching `target` (OpenType GlyphAssembly): repeat
/// extenders as few times as possible, then spread the overlap between parts
/// evenly within the connector limits. Returns the parts in order and the
/// overlap.
fn assembly_plan(assembly: &GlyphAssembly, target: f32, s: f32) -> (Vec<&GlyphPart>, f32) {
    let parts = &assembly.parts;
    let min_overlap = assembly.min_connector_overlap * s;
    let advance = |p: &GlyphPart| p.full_advance * s;
    let sum = |extender: bool| -> (f32, usize) {
        parts
            .iter()
            .filter(|p| p.extender == extender)
            .fold((0.0, 0), |(a, n), p| (a + advance(p), n + 1))
    };
    let (fixed, n_fixed) = sum(false);
    let (ext, n_ext) = sum(true);
    let mut repeats = 1;
    if n_ext > 0 {
        let max_len = |r: usize| {
            let count = n_fixed + r * n_ext;
            fixed + r as f32 * ext - count.saturating_sub(1) as f32 * min_overlap
        };
        while max_len(repeats) < target && repeats < 1000 {
            repeats += 1;
        }
    }
    let seq: Vec<&GlyphPart> = parts
        .iter()
        .flat_map(|p| std::iter::repeat_n(p, if p.extender { repeats } else { 1 }))
        .collect();
    let total: f32 = seq.iter().map(|p| advance(p)).sum();
    let joins = seq.len().saturating_sub(1);
    let overlap = if joins == 0 {
        0.0
    } else {
        let max_overlap = seq
            .windows(2)
            .map(|w| w[0].end_connector.min(w[1].start_connector) * s)
            .fold(f32::INFINITY, f32::min);
        ((total - target) / joins as f32).clamp(min_overlap, max_overlap.max(min_overlap))
    };
    (seq, overlap)
}

/// LaTeX's \arrayrulewidth (0.4pt) and \doublerulesep (2pt).
const RULE_WIDTH: f32 = 0.04;
const DOUBLE_RULE_SEP: f32 = 0.2;
/// arydshln's \dashlinedash and \dashlinegap (4pt each).
const DASH: f32 = 0.4;
const DASH_GAP: f32 = 0.4;

/// A box holding one rule, its top-left corner at `(x, y)`.
fn rule(x: f32, y: f32, width: f32, height: f32) -> LBox {
    LBox {
        ink: (x, x + width),
        ink_v: (y, y + height),
        parts: vec![Part::Item(Item::Rule(Rule {
            x,
            y,
            width,
            height,
            color: None,
        }))],
        drawn: 1,
        ..LBox::default()
    }
}

/// Draws a line `len` long from `start` with `draw(out, from, len)` for
/// each piece: one for a solid line; dashes as arydshln's default drawing
/// mode lays them out, half a dash at each end and whole dashes between,
/// spread evenly (`\xleaders`).
fn dashes(
    out: &mut LBox,
    style: LineStyle,
    start: f32,
    len: f32,
    mut draw: impl FnMut(&mut LBox, f32, f32),
) {
    if style == LineStyle::Solid || len <= DASH {
        draw(out, start, len);
        return;
    }
    let period = DASH + DASH_GAP;
    draw(out, start, DASH / 2.0);
    let middle = len - DASH - DASH_GAP;
    let n = if middle > 0.0 {
        (middle / period).floor()
    } else {
        0.0
    };
    let spare = (middle - n * period).max(0.0) / (n + 1.0);
    for i in 0..n as usize {
        let i = i as f32;
        let x =
            start + DASH / 2.0 + DASH_GAP / 2.0 + (i + 1.0) * spare + i * period + DASH_GAP / 2.0;
        draw(out, x, DASH);
    }
    draw(out, start + len - DASH / 2.0, DASH / 2.0);
}

/// [`Ctx::node`]'s box: a leaf's, or what the call of the node's layout
/// returns.
pub(crate) enum Laid<'b, 'a> {
    Leaf(Option<LBox>),
    Call(crate::stack::Call<'b, 'b, LBox, Lay<'b, 'a>>),
}

impl Future for Laid<'_, '_> {
    type Output = LBox;

    #[inline]
    fn poll(self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<LBox> {
        // SAFETY: the call is not moved out of its place (it is pinned
        // there as the box is).
        match unsafe { self.get_unchecked_mut() } {
            Laid::Leaf(b) => Poll::Ready(b.take().expect("a box polled once")),
            // SAFETY: as above.
            Laid::Call(call) => unsafe { Pin::new_unchecked(call) }.poll(cx),
        }
    }
}

/// The call of a node's layout ([`Ctx::node`]): makes its frame.
pub(crate) struct Lay<'b, 'a> {
    ctx: &'b Ctx<'a>,
    node: &'b Node,
    style: Ms,
}

impl<'b> crate::stack::Make<'b, LBox> for Lay<'b, '_> {
    #[inline(always)]
    fn make(self, out: Out<LBox>) -> crate::stack::Frame<'b> {
        layout_of(self.node)(self.ctx, self.node, self.style, out)
    }
}

/// The layout of a node: given the context, the node and the style.
type Layout<'a> = for<'b> fn(&'b Ctx<'a>, &'b Node, Ms, Out<LBox>) -> crate::stack::Frame<'b>;

/// `layout_of`'s match on `node`: for each arm, a layout (a function of
/// its own) that matches the arm's pattern again and lays the
/// node out with its body, given the context `c`, the node and the
/// `style`.
macro_rules! layouts {
    ($node:expr, |$c:ident, $n:ident, $style:ident| { $($pat:pat => $body:expr),* $(,)? }) => {
        match $node {
            $(
                #[allow(unused_variables)]
                $pat => {
                    // A function, not a closure, which would be called
                    // through a shim, another frame per level of nesting.
                    fn layout<'b>(
                        $c: &'b Ctx<'_>,
                        $n: &'b Node,
                        $style: Ms,
                        out: Out<LBox>,
                    ) -> crate::stack::Frame<'b> {
                        // The frame of the call ([`Ctx::node`]), made in
                        // place on the stack of calls.
                        $c.calls.frame(|| async move {
                            // In parentheses for an arm of several patterns.
                            #[allow(unused_parens)]
                            let ($pat) = $n else { unreachable!() };
                            out.set($body);
                        })
                    }
                    layout
                }
            )*
        }
    };
}

/// The layout of `node` (see [`Ctx::node`]).
fn layout_of<'a>(node: &Node) -> Layout<'a> {
    layouts!(node, |c, node, style| {
            // Passed through or laid out by `Ctx::node`.
            Node::Symbol { .. }
            | Node::Atom { .. }
            | Node::IndentAlign { .. }
            | Node::StyleSwitch(_, _)
            | Node::SizeSwitch(_, _)
            | Node::NonScript { .. }
            | Node::ColorSwitch(_, _)
            | Node::Discretionary { .. }
            | Node::Penalty(_, _)
            | Node::Space(_, _)
            | Node::Kern(_, _)
            | Node::Strut { .. }
            | Node::Choice(_, _)
            | Node::TextChoice(_, _)
            | Node::XMathStrut { .. }
            | Node::Rule { .. }
            | Node::Middle(_, _)
            | Node::SizedDelimiter { .. }
            | Node::DotsFor { .. }
            | Node::DisplayDelimiter { .. } => passed(),
            Node::Text { text, variant, .. } => c.text(text, *variant, style).await,
            Node::Ref {
                label,
                eq,
                definitions, ..
            } => c.reference(label, eq.as_deref(), definitions, style).await,
            Node::Equations(eq, _) => c.inline_equations(eq, style).await,
            Node::VBox {
                body,
                position,
                width: Some(width), ..
            } => c.paragraph_box(body, *position, *width, style).await,
            Node::VBox { body, position, .. } => c.vbox(body, *position, style).await,
            Node::ParBox {
                text,
                width,
                position,
                strut, ..
            } => c.par_box(text, *width, *position, *strut, style).await,
            Node::Row(items, _) => c.row(items, style).await,
            Node::Scripts { base, sup, sub, .. } => {
                c.scripted(base, sup.as_deref(), sub.as_deref(), None, style).await
            },
            Node::Frac { num, den, .. } => c.plain_frac(num, den, style).await,
            Node::GenFrac(g, _) => c.genfrac(g, style).await,
            Node::Sqrt(body, _) => c.sqrt(body, None, style).await,
            Node::Root { degree, radicand, .. } => c.sqrt(radicand, Some(degree), style).await,
            Node::Accent {
                accent,
                body,
                stretchy, ..
            } => c.accent(*accent, body, *stretchy, style).await,
            Node::Overline(body, _) => c.overline(body, style).await,
            Node::Underline(body, _) => c.underline(body, style).await,
            Node::Phantom { body, h, v, .. } => c.phantom(body, *h, *v, style).await,
            Node::HalfPhantom(body, _) => c.half_phantom(body, style).await,
            Node::Smash { body, top, bottom, .. } => c.smash(body, *top, *bottom, style).await,
            Node::Brace {
                body,
                over,
                ch,
                limits, ..
            } => c.brace(body, *over, *ch, *limits, style).await,
            Node::XArrow { .. } => c.xarrow_node(node, style).await,
            Node::Shift { dx, dy, body, .. } => c.shift(*dx, *dy, body, style).await,
            Node::Lap { side, body, .. } => c.lap(*side, body, style).await,
            Node::Bracket {
                body,
                over,
                thickness,
                height, ..
            } => c.bracket(body, *over, (*thickness, *height), style).await,
            Node::Cramped { level, body, .. } => c.cramped(*level, body, style).await,
            Node::NiceFrac { num, den, .. } => c.nice_frac(num, den, style).await,
            Node::Frame { .. } => c.frame_node(node, style).await,
            Node::Cancel {
                strike,
                body,
                to,
                thickness, ..
            } => c.cancel_node(*strike, body, to.as_deref(), *thickness, style).await,
            Node::Enclose(e, _) => c.enclose(e, style).await,
            Node::CenterOver { base, over, .. } => c.center_over(base, over, style).await,
            Node::PreScripts(parts, _) => c.prescripts(parts, None, style).await,
            Node::AdjustLimits(parts, _) => c.adjust_limits(parts, style).await,
            Node::Colored { color, body, .. } => c.colored(*color, body, style).await,
            Node::Styled { .. } => c.styled(node, style).await,
            Node::SideSet(set, _) => c.sideset(set, style).await,
            Node::Stack {
                base, over, under, ..
            } => c.stack(base, over.as_deref(), under.as_deref(), style).await,
            Node::Operator { op, .. } => c.operator(op, style).await,
            Node::Delimited { open, body, close, .. } => c.delimited(*open, body, *close, style).await,
            Node::Array(array, _) => c.array(array, style).await,
            Node::ProofTree(proofs, _) => c.proof_tree(proofs, style).await,
            Node::Inference(..) => c.proof_box(node, style).await,
            Node::Sequent(parts, _) => c.sequent(parts, style).await,
    })
}

/// The layout of a node [`Ctx::node`] lays out itself, never called.
fn passed() -> LBox {
    unreachable!("laid out by `Ctx::node`")
}

/// The `\hdotsfor` that starts cell `j` of row `i` of `array`, if one does
/// (amsmath's `\hdots@for`, the first thing in its cell): its columns and
/// spread.
fn dots_for_cell(array: &Array, i: usize, j: usize) -> Option<(u32, f32)> {
    let cell = array.rows.get(i)?.get(j)?;
    let items = match cell {
        Node::Row(items, _) => items.as_slice(),
        other => std::slice::from_ref(other),
    };
    // After the empty Ords alignments put first in a cell (`{}#`).
    items.iter().find_map(|n| match n {
        Node::DotsFor {
            columns, spread, ..
        } => Some((*columns, *spread)),
        _ => None,
    })
}

/// How many columns cell `j` of row `i` of `array` spans: one, or an
/// `\hdotsfor`'s.
fn cell_columns(array: &Array, i: usize, j: usize) -> usize {
    dots_for_cell(array, i, j).map_or(1, |(n, _)| (n as usize).max(1))
}

/// The spread of the `\hdotsfor` dots that start cell `j` of row `i`.
fn dots_spread(array: &Array, i: usize, j: usize) -> Option<f32> {
    dots_for_cell(array, i, j).map(|(_, spread)| spread)
}

/// The width of `n` columns of `array` from column `j`, of `widths`, with
/// the gaps and rules between them (cell styles scaled by `s`), as
/// [`Ctx::array_rows_with`] places them.
fn spanned_width(array: &Array, widths: &[f32], j: usize, n: usize, s: f32) -> f32 {
    let gap = |k: usize| {
        array
            .column_gaps
            .get(k)
            .or(array.column_gaps.last())
            .copied()
            .unwrap_or(0.0)
            * s
    };
    let rules = |k: usize| array.vlines.get(k).map_or(0, Vec::len).saturating_sub(1) as f32;
    (j..j + n).map(|k| widths[k]).sum::<f32>()
        + (j..j + n - 1)
            .map(|k| gap(k) + rules(k + 1) * DOUBLE_RULE_SEP)
            .sum::<f32>()
}

/// The label `b` of an extensible arrow, copied, at a scale of `scale`
/// with `k[0]` and `k[1]` mu before and after it.
fn pad_label(b: &LBox, k: [u16; 4], scale: f32) -> LBox {
    let (before, after) = (f32::from(k[0]) / 18.0, f32::from(k[1]) / 18.0);
    let mut padded = LBox {
        width: (before + after) * scale + b.width,
        ascent: b.ascent,
        descent: b.descent,
        ..LBox::default()
    };
    padded.append_copy(b, before * scale, 0.0);
    padded
}

/// The row `\adjustlimits` makes of its `parts`, the first operator in
/// display style deeper than the second if `first_deeper`.
fn adjusted_row(adjusted_limits: &AdjustedLimits, first_deeper: bool) -> Node {
    let [op1, lim1, op2, lim2] = &adjusted_limits.parts;
    let display = |n: &Node| {
        Node::Row(
            vec![Node::StyleSwitch(Style::Display, Span::NONE), n.clone()],
            Span::NONE,
        )
    };
    let cramped = |n: &Node| Node::Cramped {
        level: Some(Style::Script),
        body: Box::new(n.clone()),
        span: Span::NONE,
    };
    let vphantom = |n: Node| Node::Phantom {
        body: Box::new(n),
        h: false,
        v: true,
        span: Span::NONE,
    };
    // `\mathop{#1\vphantom{\displaystyle #2}}\limits`; the second
    // with what follows the pair (`^{sup}`, `\nolimits`).
    let op = |n: &Node, other: Option<&Node>, limits: Limits| Node::Operator {
        op: Operator::Body(Box::new(match other {
            Some(other) => Node::Row(vec![n.clone(), vphantom(display(other))], Span::NONE),
            None => n.clone(),
        })),
        limits,
        span: Span::NONE,
    };
    let second = adjusted_limits.limits;
    // `\mathsm@sh` (no height) of `limit` and the `\vphantom` of `other`.
    let adjusted = |limit: &Node, other: &Node| {
        Node::Row(
            vec![
                Node::Smash {
                    body: Box::new(cramped(limit)),
                    top: true,
                    bottom: false,
                    span: Span::NONE,
                },
                vphantom(cramped(other)),
            ],
            Span::NONE,
        )
    };
    let scripts = |base: Node, sup: Option<&Node>, sub: Node| Node::Scripts {
        base: Box::new(base),
        sup: sup.map(|n| Box::new(n.clone())),
        sub: Some(Box::new(sub)),
        span: Span::NONE,
    };
    let sup = adjusted_limits.sup.as_ref();
    let row = if first_deeper {
        vec![
            scripts(op(op1, None, Limits::Always), None, lim1.clone()),
            scripts(op(op2, Some(op1), second), sup, adjusted(lim2, lim1)),
        ]
    } else {
        vec![
            scripts(
                op(op1, Some(op2), Limits::Always),
                None,
                adjusted(lim1, lim2),
            ),
            scripts(op(op2, None, second), sup, lim2.clone()),
        ]
    };
    Node::Row(row, Span::NONE)
}

/// Whether `n`, after `\prescript`'s scripts, is the atom they are
/// measured on.
fn atom_after_prescript(n: &Node) -> bool {
    !matches!(
        n,
        Node::StyleSwitch(_, _)
            | Node::SizeSwitch(_, _)
            | Node::ColorSwitch(_, _)
            | Node::NonScript { .. }
            | Node::Penalty(_, _)
            | Node::Discretionary { .. }
            | Node::Space(_, _)
            | Node::Kern(_, _)
            | Node::PreScripts(_, _)
    )
}

/// The row of the laid out `elems` of a list, side by side (kept out of
/// [`Ctx::row_with_style`], whose frame is on the stack while they are
/// laid out).
fn join_elems(elems: Vec<Elem>) -> LBox {
    let mut out = LBox::default();
    for elem in elems {
        let Elem::Piece(p) = elem else { continue };
        out.width += p.space_before;
        out.ascent = out.ascent.max(p.b.ascent);
        out.descent = out.descent.max(p.b.descent);
        out.italic = p.b.italic;
        let (x, w) = (out.width, p.b.width);
        out.append(p.b, x, 0.0);
        out.width += w;
    }
    out
}

/// The branch of a `\mathchoice` for `style`.
fn chosen(choices: &[Node; 4], style: Ms) -> &Node {
    &choices[match style.level {
        Style::Display => 0,
        Style::Text => 1,
        Style::Script => 2,
        Style::ScriptScript => 3,
    }]
}

/// The style a [`Node::Styled`]'s body is laid out in: its color, which is
/// the node's own (MathJax's `mathcolor` on it), over the one around it.
fn styled_style(node: &Node, style: Ms) -> Ms {
    match node {
        Node::Styled {
            color: Some(color), ..
        } => Ms {
            color: Some(*color),
            ..style
        },
        _ => style,
    }
}

/// The color html's `\style` puts on `node`: `Some(None)` for a node with
/// no style, `Some(color)` for a style of color only (the innermost
/// color, painted first), `None` for one with a border or background,
/// which makes the node a box.
fn style_color(node: &Node) -> Option<Option<Color>> {
    let mut out = None;
    let mut node = node;
    while let Node::Styled {
        body,
        color,
        background,
        rule,
        ..
    } = node
    {
        if background.is_some() || rule.em != 0.0 {
            return None;
        }
        // The innermost color.
        out = (*color).or(out);
        node = body;
    }
    Some(out)
}

/// Replaces each `\mathchoice` in a list by the items of the branch for the
/// style in effect there, as TeX splices the chosen list into the
/// surrounding one (tex.web §731), so its atoms take part in the spacing
/// and line breaking of the list.
fn resolve_choices(nodes: &[Node], style: Ms) -> Vec<Node> {
    let mut style = style;
    let mut out = Vec::with_capacity(nodes.len());
    // The lists being walked, the innermost last, each with the size and
    // color to set again after it (a branch's): a loop, as choices nest as
    // deep as the formula.
    let mut lists = vec![(nodes.iter(), None)];
    while let Some((list, _)) = lists.last_mut() {
        let Some(node) = list.next() else {
            // A size or color set in a branch ends with it, as a font or
            // color change ends with its group.
            if let Some((_, Some((size, color)))) = lists.pop() {
                if style.size != size {
                    style.size = size;
                    out.push(Node::SizeSwitch(size, Span::NONE));
                }
                if style.color != color {
                    style.color = color;
                    out.push(Node::ColorSwitch(color, Span::NONE));
                }
            }
            continue;
        };
        match node {
            Node::StyleSwitch(level, _) => {
                style = style.with_level(*level);
                out.push(node.clone());
            }
            Node::SizeSwitch(size, _) => {
                style.size = *size;
                out.push(node.clone());
            }
            Node::ColorSwitch(color, _) => {
                style.color = *color;
                out.push(node.clone());
            }
            Node::Choice(..) | Node::TextChoice(..) => {
                let restore = Some((style.size, style.color));
                let branch = match node {
                    Node::Choice(choices, _) => chosen(choices, style),
                    Node::TextChoice(body, _) => {
                        // `\textstyle X` in display style, `X` in the
                        // others: the style switch stays, as in TeX.
                        if style.level == Style::Display {
                            style = style.with_level(Style::Text);
                            out.push(Node::StyleSwitch(Style::Text, Span::NONE));
                        }
                        body
                    }
                    _ => unreachable!(),
                };
                let items = match branch {
                    Node::Row(items, _) => items.as_slice(),
                    other => std::slice::from_ref(other),
                };
                lists.push((items.iter(), restore));
            }
            other => out.push(other.clone()),
        }
    }
    out
}

/// Applies TeX rule 5/6: a Bin atom becomes Ord when it cannot be binary
/// (at the start, or after/before an operator, relation, open or punctuation).
fn effective_classes(nodes: &[Node]) -> Vec<Option<AtomClass>> {
    use AtomClass::*;
    let mut classes: Vec<Option<AtomClass>> = nodes.iter().map(Node::class).collect();
    let mut prev: Option<usize> = None;
    for i in 0..classes.len() {
        let Some(class) = classes[i] else { continue };
        let prev_class = prev.and_then(|p| classes[p]);
        if class == Bin && matches!(prev_class, None | Some(Bin | Op | Rel | Open | Punct)) {
            classes[i] = Some(Ord);
        }
        if matches!(class, Rel | Close | Punct) && prev_class == Some(Bin) {
            classes[prev.unwrap()] = Some(Ord);
        }
        prev = Some(i);
    }
    if let Some(p) = prev {
        if classes[p] == Some(Bin) {
            classes[p] = Some(Ord);
        }
    }
    classes
}

/// TeX inter-atom spacing in mu (1/18 em), TeXbook chapter 18, table on
/// p. 170. Medium and thick spaces, and thin spaces next to Punct and Inner,
/// are dropped in script styles.
fn spacing_mu(left: AtomClass, right: AtomClass, style: Ms) -> f32 {
    use AtomClass::*;
    const THIN: f32 = 3.0;
    const MEDIUM: f32 = 4.0;
    const THICK: f32 = 5.0;
    // (space, applies in script styles too)
    let (space, always) = match (left, right) {
        (Ord, Op) | (Op, Ord) | (Op, Op) | (Close, Op) | (Inner, Op) => (THIN, true),
        (Ord | Op | Close | Inner, Inner) | (Inner, Ord | Open | Punct) => (THIN, false),
        (Punct, Ord | Op | Rel | Open | Close | Punct | Inner) => (THIN, false),
        (Ord | Close | Inner, Bin) | (Bin, Ord | Op | Open | Inner) => (MEDIUM, false),
        (Ord | Op | Close | Inner, Rel) | (Rel, Ord | Op | Open | Inner) => (THICK, false),
        _ => (0.0, true),
    };
    if always || !style.is_script() {
        space
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::StubFont;
    use crate::parse;

    fn lay(src: &str, style: Style) -> DisplayList {
        layout(&parse(src).unwrap(), &StubFont::default(), style)
    }

    fn glyphs(dl: &DisplayList) -> Vec<&Glyph> {
        dl.items
            .iter()
            .filter_map(|i| match i {
                Item::Glyph(g) => Some(g),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn binary_operator_gets_medium_space() {
        let dl = lay("a+b", Style::Text);
        let g = glyphs(&dl);
        let mu = 1.0 / 18.0;
        // StubFont: 'a' and 'b' are 0.5 wide plus 0.03 and 0.05 italic correction (rule 17).
        assert!((g[1].x - (0.53 + 4.0 * mu)).abs() < 1e-5);
        assert!((dl.width - (0.53 + 0.78 + 0.55 + 8.0 * mu)).abs() < 1e-5);
    }

    #[test]
    fn leading_minus_is_unary() {
        let dl = lay("-a", Style::Text);
        let g = glyphs(&dl);
        assert!((g[1].x - 0.78).abs() < 1e-5, "no space after unary minus");
    }

    #[test]
    fn superscript_is_raised_and_scaled() {
        let dl = lay("x^2", Style::Text);
        let g = glyphs(&dl);
        assert_eq!(g[1].scale, 0.7);
        assert!(g[1].y < 0.0);
        assert!(dl.ascent > 0.45);
    }

    #[test]
    fn subscript_and_superscript_do_not_collide() {
        let dl = lay("x_1^2", Style::Text);
        let g = glyphs(&dl);
        let (sup, sub) = (g[1], g[2]);
        let sup_bottom = sup.y; // digit has no descent
        let sub_top = sub.y - 0.65 * sub.scale;
        assert!(sub_top - sup_bottom >= 0.16 - 1e-5);
    }

    #[test]
    fn fraction_draws_rule_on_axis() {
        let dl = lay(r"\frac{a}{b}", Style::Display);
        let rule = dl
            .items
            .iter()
            .find_map(|i| match i {
                Item::Rule(r) => Some(r),
                _ => None,
            })
            .unwrap();
        let c = MathConstants::default();
        assert!((rule.y + rule.height / 2.0 + c.axis_height).abs() < 1e-5);
        let g = glyphs(&dl);
        assert!(g[0].y < rule.y, "numerator above the bar");
        assert!(
            g[1].y - 0.70 > rule.y + rule.height,
            "denominator below the bar"
        );
    }

    #[test]
    fn display_fraction_is_taller_than_text_fraction() {
        let d = lay(r"\frac{a}{b}", Style::Display);
        let t = lay(r"\frac{a}{b}", Style::Text);
        assert!(d.ascent + d.descent > t.ascent + t.descent);
    }

    #[test]
    fn ink_bounds_cover_overhang() {
        // StubFont: ∫ is 0.55 wide and its ink reaches 0.70 (operators do not
        // get rule 17's italic correction).
        let dl = lay(r"\int", Style::Text);
        assert!((dl.width - 0.55).abs() < 1e-5);
        assert!((dl.ink_right - 0.70).abs() < 1e-5);
        assert_eq!(dl.ink_left, 0.0);
        // Ink never shrinks the advance box.
        let dl = lay("a", Style::Text);
        assert!(dl.ink_right >= dl.width);
    }

    #[test]
    fn rule_17_adds_italic_correction_to_bare_characters_only() {
        // StubFont 'f' is 0.5 wide with a 0.05 italic correction.
        let bare = lay("f", Style::Text);
        assert!((bare.width - 0.55).abs() < 1e-5);
        // With a superscript the correction places the script instead.
        let dl = lay("f^2", Style::Text);
        assert!((find(&dl, '2')[0].x - 0.55).abs() < 1e-5);
        // With a subscript it is not added: the subscript starts at 0.5.
        let dl = lay("f_2", Style::Text);
        assert!((find(&dl, '2')[0].x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn sqrt_covers_its_body() {
        let dl = lay(r"\sqrt{\frac{a}{b}}", Style::Display);
        let body = lay(r"\frac{a}{b}", Style::Display);
        assert!(dl.ascent > body.ascent);
        assert!(dl.descent >= body.descent);
        assert!(dl.width > body.width);
    }

    fn find(dl: &DisplayList, ch: char) -> Vec<&Glyph> {
        glyphs(dl)
            .into_iter()
            .filter(|g| g.codepoint == ch)
            .collect()
    }

    #[test]
    fn limits_go_above_and_below_in_display_style() {
        let dl = lay(r"\sum_{i}^{n}", Style::Display);
        let g = glyphs(&dl);
        let (op, sup, sub) = (g[0], g[1], g[2]);
        assert_eq!(op.codepoint, '∑');
        // StubFont: ∑ is 1.0 wide, 0.75 up and 0.25 down; scripts are 0.7 × 0.5 wide.
        assert!(sup.y < op.y - 0.75, "upper limit above the operator");
        assert!(sub.y > op.y + 0.25, "lower limit below the operator");
        // Script letters are 0.7 × 0.53 wide, including rule 17's italic correction.
        let w = 0.7 * 0.53;
        assert!((sup.x - (1.0 - w) / 2.0).abs() < 1e-5, "centered");
        assert!((sub.x - (1.0 - w) / 2.0).abs() < 1e-5, "centered");
    }

    #[test]
    fn text_style_and_nolimits_put_scripts_at_the_side() {
        for (src, style) in [
            (r"\sum_{i}^{n}", Style::Text),
            (r"\sum\nolimits_{i}^{n}", Style::Display),
            (r"\int_{a}^{b}", Style::Display),
        ] {
            let dl = lay(src, style);
            let g = glyphs(&dl);
            assert!(
                g[1].x >= g[0].x + 0.5,
                "{src}: superscript beside the operator"
            );
        }
        let dl = lay(r"\int\limits_{a}^{b}", Style::Text);
        let g = glyphs(&dl);
        assert!(
            g[1].y < g[0].y - 0.8,
            "\\limits forces limits in text style"
        );
    }

    #[test]
    fn operators_are_centered_on_the_axis() {
        let dl = lay(r"\prod", Style::Text);
        let op = glyphs(&dl)[0];
        // StubFont ∏: 0.75 up, 0.25 down; its center must sit on the axis (0.25).
        let center = -op.y + (0.75 - 0.25) / 2.0;
        assert!((center - 0.25).abs() < 1e-5);
    }

    #[test]
    fn operator_names_are_upright_and_spaced_like_operators() {
        let dl = lay(r"\sin x", Style::Text);
        let g = glyphs(&dl);
        let name: String = g[..3].iter().map(|g| g.codepoint).collect();
        assert_eq!(name, "sin", "upright, not math italic");
        assert!(
            (g[3].x - (1.5 + 3.0 / 18.0)).abs() < 1e-5,
            "thin space after Op"
        );
    }

    #[test]
    fn delimiters_cover_the_body_and_center_on_the_axis() {
        let dl = lay(r"\left( \frac{a}{b} \right)", Style::Display);
        let body = lay(r"\frac{a}{b}", Style::Display);
        let open = find(&dl, '(')[0];
        let close = find(&dl, ')')[0];
        assert_eq!(open.scale, close.scale);
        // StubFont parentheses are 1.0 tall at scale 1 and get scaled up.
        let delta = (body.ascent - 0.25).max(body.descent + 0.25);
        assert!(open.scale >= 2.0 * delta * 0.901 - 1e-5, "covers the body");
        let center = -open.y + (0.75 - 0.25) / 2.0 * open.scale;
        assert!((center - 0.25).abs() < 1e-5, "centered on the axis");
        assert!(dl.ascent >= body.ascent && dl.descent >= body.descent);
    }

    #[test]
    fn small_bodies_keep_normal_size_delimiters() {
        let dl = lay(r"\left( x \right)", Style::Text);
        assert_eq!(find(&dl, '(')[0].scale, 1.0);
    }

    #[test]
    fn null_delimiter_is_an_empty_space() {
        let dl = lay(r"\left. x \right)", Style::Text);
        let g = glyphs(&dl);
        assert!((g[0].x - 0.12).abs() < 1e-5);
    }

    #[test]
    fn delimited_groups_are_inner_atoms() {
        // Ord followed by Inner gets a thin space.
        let dl = lay(r"a \left( b \right)", Style::Text);
        assert!((find(&dl, '(')[0].x - (0.53 + 3.0 / 18.0)).abs() < 1e-5);
    }

    #[test]
    fn big_delimiters_have_fixed_sizes() {
        // amsmath's: n × 1.2 times a parenthesis's height and depth (1.0 in
        // StubFont, which scales its glyphs to the size asked for), less
        // \delimiterfactor's 901, in any style.
        for (cmd, n) in [("big", 1.0), ("Big", 1.5), ("bigg", 2.0), ("Bigg", 2.5)] {
            for style in [Style::Display, Style::Text, Style::Script] {
                let dl = lay(&format!(r"\{cmd}("), style);
                let height = n * 1.2 * 0.901;
                assert!((glyphs(&dl)[0].scale - height).abs() < 1e-5, "{cmd}");
            }
        }
    }

    #[test]
    fn scripts_on_a_box_follow_its_height() {
        let boxed = lay(r"\left( \frac{a}{b} \right)", Style::Display);
        let dl = lay(r"\left( \frac{a}{b} \right)^2", Style::Display);
        let sup = find(&dl, '2')[0];
        let drop_max = MathConstants::default().superscript_baseline_drop_max;
        assert!(-sup.y >= boxed.ascent - drop_max - 1e-5);
    }

    #[test]
    fn array_columns_align_and_rows_stack_on_struts() {
        let dl = lay(
            r"\begin{array}{lcr} a & a & a \\ aa & aa & aa \end{array}",
            Style::Text,
        );
        let g = glyphs(&dl);
        // StubFont 'a' is 0.53 wide with its italic correction: columns are
        // 1.06 wide, 1.0 apart, with 0.5 at each edge.
        assert!((dl.width - 6.18).abs() < 1e-5);
        let xs: Vec<f32> = g[..3].iter().map(|g| g.x).collect();
        for (x, want) in xs.iter().zip([0.5, 2.825, 5.15]) {
            assert!((x - want).abs() < 1e-5, "{xs:?}");
        }
        // Rows are strut-sized: 0.7 × 1.2 above and 0.3 × 1.2 below.
        assert!((g[3].y - g[0].y - 1.2).abs() < 1e-5);
    }

    #[test]
    fn arrays_are_centered_on_the_axis() {
        let dl = lay(r"\begin{matrix} a \\ b \\ c \end{matrix}", Style::Text);
        assert!(((dl.ascent - dl.descent) / 2.0 - 0.25).abs() < 1e-5);
    }

    #[test]
    fn row_spacing_adds_extra_gaps() {
        let dl = lay(r"\begin{matrix} a \\[1em] a \end{matrix}", Style::Text);
        let g = glyphs(&dl);
        assert!((g[1].y - g[0].y - 2.2).abs() < 1e-5);
    }

    #[test]
    fn aligned_keeps_the_space_before_relations() {
        let dl = lay(r"\begin{aligned} a &= b \end{aligned}", Style::Display);
        let eq = find(&dl, '=')[0];
        // Column 0 is 0.53 wide; then a thick space (5 mu) after the empty Ord.
        assert!((eq.x - (0.53 + 5.0 / 18.0)).abs() < 1e-5);
    }

    #[test]
    fn middle_delimiters_match_the_outer_ones() {
        let dl = lay(r"\left( \frac{a}{b} \middle| c \right)", Style::Display);
        let open = find(&dl, '(')[0];
        let mid = find(&dl, '|')[0];
        // StubFont: '(' is 0.75 up / 0.25 down, '|' is 0.68 up / 0 down, so
        // equal heights need different scales.
        assert!(open.scale > 1.0);
        assert!(
            (open.scale * 1.0 - mid.scale * 0.68).abs() < 1e-5,
            "same height"
        );
        // Both centered on the axis.
        let center = |g: &Glyph, up: f32, down: f32| -g.y + (up - down) / 2.0 * g.scale;
        assert!((center(open, 0.75, 0.25) - 0.25).abs() < 1e-5);
        assert!((center(mid, 0.68, 0.0) - 0.25).abs() < 1e-5);
        assert!(mid.x > open.x && mid.x < find(&dl, ')')[0].x);
    }

    #[test]
    fn negative_row_spacing_keeps_every_row_inside_the_bounds() {
        let dl = lay(r"\begin{matrix} a \\[-2em] b \end{matrix}", Style::Text);
        let g = glyphs(&dl);
        assert!(g[1].y < g[0].y, "the second row moved above the first");
        for m in g {
            // StubFont letters are 0.45 up, 0 down.
            assert!(-m.y + 0.45 <= dl.ascent + 1e-5, "{m:?} above {}", dl.ascent);
            assert!(m.y <= dl.descent + 1e-5, "{m:?} below {}", dl.descent);
        }
        assert!(
            ((dl.ascent - dl.descent) / 2.0 - 0.25).abs() < 1e-5,
            "centered"
        );
    }

    #[test]
    fn middle_with_scripts_still_stretches() {
        let dl = lay(r"\left( \frac{a}{b} \middle|_x c \right)", Style::Display);
        let open = find(&dl, '(')[0];
        let mid = find(&dl, '|')[0];
        assert!(
            (open.scale * 1.0 - mid.scale * 0.68).abs() < 1e-5,
            "same height"
        );
        let x = find(&dl, '\u{1D465}')[0];
        assert!(
            x.x > mid.x && x.y > 0.0,
            "subscript after and below the bar"
        );
    }

    #[test]
    fn cramped_styles_raise_superscripts_less() {
        let c = MathConstants::default();
        let normal = lay("x^2", Style::Text);
        assert!((find(&normal, '2')[0].y + c.superscript_shift_up).abs() < 1e-5);
        // Radicands (rule 11) and denominators (rule 15) are cramped.
        let root = lay(r"\sqrt{x^2}", Style::Text);
        assert!((find(&root, '2')[0].y + c.superscript_shift_up_cramped).abs() < 1e-5);
        let frac = lay(r"\frac{1}{x^2}", Style::Display);
        let (x, two) = (find(&frac, '\u{1D465}')[0], find(&frac, '2')[0]);
        assert!((two.y - x.y + c.superscript_shift_up_cramped).abs() < 1e-5);
        // Numerators are not.
        let frac = lay(r"\frac{x^2}{1}", Style::Display);
        let (x, two) = (find(&frac, '\u{1D465}')[0], find(&frac, '2')[0]);
        assert!((two.y - x.y + c.superscript_shift_up).abs() < 1e-5);
        // Subscripts are cramped, so a superscript inside one is lower.
        let sub = lay("x_{a^2}", Style::Text);
        let (a, two) = (find(&sub, '\u{1D44E}')[0], find(&sub, '2')[0]);
        assert!((two.y - a.y + c.superscript_shift_up_cramped * 0.7).abs() < 1e-5);
    }

    #[test]
    fn rule_18e_raises_a_low_superscript_above_a_subscript() {
        // StubFont 'g' descends 0.2 (0.14 at script size), so the superscript
        // bottom would sit below SuperscriptBottomMaxWithSubscript.
        let c = MathConstants::default();
        let dl = lay("x_1^g", Style::Text);
        let g = find(&dl, '\u{1D454}')[0];
        let bottom = -g.y - 0.2 * 0.7;
        assert!((bottom - c.superscript_bottom_max_with_subscript).abs() < 1e-5);
        let one = find(&dl, '1')[0];
        let gap = bottom - (0.65 * 0.7 - one.y);
        assert!(gap >= c.sub_superscript_gap_min - 1e-5, "gap {gap}");
    }

    #[test]
    fn rule_18e_leaves_well_separated_scripts_alone() {
        // In a cramped radicand the scripts of x_i^a are already 0.221 apart
        // (minimum 0.16), so the superscript keeps its cramped shift.
        let c = MathConstants::default();
        let dl = lay(r"\sqrt{x_i^a}", Style::Text);
        let a = find(&dl, '\u{1D44E}')[0];
        assert!(
            (-a.y - c.superscript_shift_up_cramped).abs() < 1e-5,
            "{}",
            -a.y
        );
    }

    #[test]
    fn limits_get_big_op_spacing_outside() {
        let dl = lay(r"\sum^{n}", Style::Display);
        let n = find(&dl, '\u{1D45B}')[0];
        // StubFont 'n' rises 0.45 at scale 1; \bigopspacing5 is XeTeX's
        // StackGapMin.
        let gap = MathConstants::default().stack_gap_min;
        assert!((dl.ascent - (-n.y + 0.45 * 0.7 + gap)).abs() < 1e-5);
    }

    #[test]
    fn style_switches_keep_the_spacing_context() {
        // A redundant switch changes nothing: `+` stays binary.
        let plain = lay("a+b", Style::Text);
        let switched = lay(r"a\textstyle+b", Style::Text);
        assert_eq!(plain, switched);
    }

    #[test]
    fn middle_after_a_style_switch_still_stretches() {
        let plain = lay(r"\left(\frac{a}{b}\middle|c\right)", Style::Text);
        let switched = lay(r"\left(\textstyle\frac{a}{b}\middle|c\right)", Style::Text);
        assert_eq!(plain, switched);
        assert!(find(&switched, '|')[0].scale > 1.0);
        // A switch before \middle carries into the next segment.
        let dl = lay(r"\left( a \scriptstyle b \middle| c \right)", Style::Text);
        assert_eq!(find(&dl, '\u{1D450}')[0].scale, 0.7);
    }

    #[test]
    fn style_switches_change_the_rest_of_the_group() {
        let dl = lay(r"\displaystyle \sum_{i}^{n}", Style::Text);
        let g = glyphs(&dl);
        assert!(g[1].y < g[0].y - 0.75, "display style puts limits above");
        let dl = lay(r"a {\scriptstyle b} c", Style::Text);
        let scales: Vec<f32> = glyphs(&dl).iter().map(|g| g.scale).collect();
        assert_eq!(scales, [1.0, 0.7, 1.0]);
    }

    /// StubFont plus a three-part assembly (bottom, extender, top) for every
    /// character, each part 1.0 long with 0.3 connectors.
    struct AssemblyFont(StubFont);

    impl MathFont for AssemblyFont {
        fn glyph(&self, ch: char) -> Option<GlyphMetrics> {
            self.0.glyph(ch)
        }

        fn constants(&self) -> &MathConstants {
            self.0.constants()
        }

        fn vertical_assembly(&self, ch: char) -> Option<GlyphAssembly> {
            let part = |extender| GlyphPart {
                glyph: self.0.glyph(ch).unwrap(),
                full_advance: 1.0,
                start_connector: 0.3,
                end_connector: 0.3,
                extender,
            };
            Some(GlyphAssembly {
                parts: vec![part(false), part(true), part(false)],
                min_connector_overlap: 0.1,
            })
        }

        fn horizontal_assembly(&self, ch: char) -> Option<GlyphAssembly> {
            self.vertical_assembly(ch)
        }
    }

    /// The top of the first rule (radical overbar, overline) in `dl`.
    fn rule_top(dl: &DisplayList) -> f32 {
        rule(dl).y
    }

    #[test]
    fn radicals_follow_their_content_unless_given_a_strut() {
        // TeXbook chapter 18: \sqrt{a}, \sqrt{d} and \sqrt{y} differ.
        // (StubFont: a is 0.45 tall, d 0.70, y 0.45 tall and 0.20 deep.)
        let plain: Vec<DisplayList> = ["a", "d", "y"]
            .iter()
            .map(|c| lay(&format!(r"\sqrt{{{c}}}"), Style::Text))
            .collect();
        assert!(
            rule_top(&plain[1]) < rule_top(&plain[0]),
            "d is taller than a"
        );
        assert!(plain[2].descent > plain[0].descent, "y is deeper than a");
        // \mathstrut makes them all as tall and deep as a parenthesis.
        let strut: Vec<DisplayList> = ["a", "d", "y"]
            .iter()
            .map(|c| lay(&format!(r"\sqrt{{\mathstrut {c}}}"), Style::Text))
            .collect();
        for dl in &strut[1..] {
            assert_eq!(rule_top(dl), rule_top(&strut[0]));
            assert_eq!(dl.descent, strut[0].descent);
        }
    }

    #[test]
    fn vphantom_and_smash_adjust_heights_without_drawing() {
        // \vphantom{b} lifts the overline over `a` to where it is over `b`.
        let phantom = lay(r"\overline{\vphantom{b}a}", Style::Text);
        assert_eq!(
            rule_top(&phantom),
            rule_top(&lay(r"\overline{b}", Style::Text))
        );
        assert_eq!(glyphs(&phantom).len(), 1, "the phantom draws nothing");
        // \smash[b]{y} hides y's depth from the radical, which then matches
        // \sqrt{a}; the list's bounds still cover the drawn descender.
        let smashed = lay(r"\sqrt{\smash[b]{y}}", Style::Text);
        let a = lay(r"\sqrt{a}", Style::Text);
        assert_eq!(rule_top(&smashed), rule_top(&a));
        assert_eq!(find(&smashed, '√')[0].scale, find(&a, '√')[0].scale);
        assert!(smashed.descent >= 0.2 - 1e-5, "descender not clipped");
        // \hphantom keeps only the width.
        let gap = lay(r"\hphantom{ab}", Style::Text);
        assert!((gap.width - lay("ab", Style::Text).width).abs() < 1e-5);
        assert_eq!((gap.ascent, gap.descent, gap.items.len()), (0.0, 0.0, 0));
    }

    #[test]
    fn strut_has_baselineskip_height_and_depth() {
        let dl = lay(r"\strut", Style::Text);
        assert_eq!((dl.ascent, dl.descent, dl.width), (0.84, 0.36, 0.0));
    }

    #[test]
    fn cancel_keeps_the_width_and_depth() {
        // cancel.sty's \ooalign: the box's width and depth, the line's top
        // (or the value's) as its height.
        let font = StubFont::default();
        let ctx = Ctx::new(&font);
        let style = Ms::new(Style::Text);
        let plain = ctx.run(ctx.node(&parse("y").unwrap(), style));
        for src in [
            r"\cancel{y}",
            r"\bcancel{y}",
            r"\xcancel{y}",
            r"\cancelto{0}{y}",
        ] {
            let b = ctx.run(ctx.node(&parse(src).unwrap(), style));
            assert_eq!((b.width, b.descent), (plain.width, plain.descent), "{src}");
            assert!(b.ascent > plain.ascent, "{src}");
        }
        // MathJax's \enclose widens the box on each side it draws on.
        let b = ctx.run(ctx.node(&parse(r"\enclose{left}{y}").unwrap(), style));
        assert!((b.width - plain.width - 0.267).abs() < 1e-5);
        assert_eq!((b.ascent, b.descent), (plain.ascent, plain.descent));
    }

    #[test]
    fn horizontal_assembly_reaches_the_target_width() {
        let font = AssemblyFont(StubFont::default());
        let ctx = Ctx::new(&font);
        let st = ctx.stretch_horizontal('x', 4.5, 1.0);
        assert_eq!(st.b.items().len(), 5);
        assert!((st.b.width - 4.5).abs() < 1e-5);
        let xs: Vec<f32> =
            st.b.items()
                .iter()
                .map(|i| match i {
                    Item::Glyph(g) => g.x,
                    Item::Rule(_) | Item::Path(_) => unreachable!(),
                })
                .collect();
        assert!(xs.windows(2).all(|w| w[1] > w[0]), "left to right: {xs:?}");
        assert_eq!(xs[0], 0.0);
    }

    fn rule(dl: &DisplayList) -> &Rule {
        dl.items
            .iter()
            .find_map(|i| match i {
                Item::Rule(r) => Some(r),
                _ => None,
            })
            .expect("a rule")
    }

    #[test]
    fn accents_sit_on_short_bases_and_rise_with_tall_ones() {
        // StubFont: 'a' is 0.45 tall and 0.5 wide, 'A' 0.68 tall; the accent
        // is 0.6 wide and 0.68 tall, attached at its middle.
        let c = MathConstants::default();
        let low = lay(r"\hat a", Style::Text);
        let acc = find(&low, '\u{0302}')[0];
        assert_eq!(acc.y, 0.0, "no lift: 'a' is AccentBaseHeight tall");
        assert!((acc.x - (0.25 - 0.3)).abs() < 1e-5, "attachments aligned");
        let high = lay(r"\hat A", Style::Text);
        let acc = find(&high, '\u{0302}')[0];
        let lift = 0.68 - c.accent_base_height;
        assert!((acc.y + lift).abs() < 1e-5);
        assert!((high.ascent - (lift + 0.68)).abs() < 1e-5);
    }

    #[test]
    fn scripts_on_an_accented_character_ignore_the_accent() {
        // tex.web §742: the scripts attach to the character itself.
        let y = |src: &str, ch: char| find(&lay(src, Style::Text), ch)[0].y;
        assert_eq!(y(r"\hat{x}^2", '2'), y("x^2", '2'));
        assert_eq!(y(r"\hat{g}_i", '\u{1D456}'), y("g_i", '\u{1D456}'));
        // ... and horizontally they sit where they would without the accent.
        let x = |src: &str| find(&lay(src, Style::Text), '\u{1D456}')[0].x;
        assert_eq!(x(r"\hat{f}_i"), x("f_i"));
        // The accent is still drawn over the character.
        let dl = lay(r"\hat{x}^2", Style::Text);
        assert_eq!(find(&dl, '\u{0302}').len(), 1);
    }

    #[test]
    fn overline_and_underline_draw_rules_a_gap_away() {
        let c = MathConstants::default();
        let dl = lay(r"\overline{a}", Style::Text);
        let gap = c.overbar_vertical_gap + c.overbar_rule_thickness;
        assert!((rule(&dl).y + (0.45 + gap)).abs() < 1e-5);
        assert!((dl.ascent - (0.45 + gap + c.overbar_extra_ascender)).abs() < 1e-5);
        // StubFont 'g' descends 0.2.
        let dl = lay(r"\underline{g}", Style::Text);
        assert!((rule(&dl).y - (0.2 + c.underbar_vertical_gap)).abs() < 1e-5);
        let depth = 0.2 + c.underbar_vertical_gap + c.underbar_rule_thickness;
        assert!((dl.descent - (depth + c.underbar_extra_descender)).abs() < 1e-5);
    }

    #[test]
    fn braces_go_over_the_body_and_labels_over_the_brace() {
        let c = MathConstants::default();
        let dl = lay(r"\overbrace{a}^{b}", Style::Text);
        let brace = find(&dl, '⏞')[0];
        let label = find(&dl, '\u{1D44F}')[0];
        // StubFont's brace has no ink below its baseline.
        assert!((brace.y + (0.45 + c.stretch_stack_gap_below_min)).abs() < 1e-5);
        assert!(label.y < brace.y - 0.68, "label above the brace");
        let dl = lay(r"\underbrace{a}_{b}", Style::Text);
        let brace = find(&dl, '⏟')[0];
        let label = find(&dl, '\u{1D44F}')[0];
        assert!(brace.y > 0.0 && label.y > brace.y);
    }

    #[test]
    fn stacks_are_spaced_as_their_class() {
        // \overset{d}{=} is a relation, so '=' sits where it does in X = Y.
        let plain = lay("X = Y", Style::Text);
        let stacked = lay(r"X \overset{d}{=} Y", Style::Text);
        let eq = |dl: &DisplayList| find(dl, '=')[0].x;
        assert!((eq(&plain) - eq(&stacked)).abs() < 1e-5);
        assert!(find(&stacked, '\u{1D451}')[0].y < -0.58, "d above '='");
    }

    #[test]
    fn roots_put_the_degree_before_the_surd() {
        let c = MathConstants::default();
        let plain = lay(r"\sqrt{x}", Style::Text);
        let dl = lay(r"\sqrt[3]{x}", Style::Text);
        let three = find(&dl, '3')[0];
        assert_eq!(three.scale, 0.5, "scriptscript");
        // 0.278 + 0.25 - 0.556 < 0, so the surd stays at 0 and the degree
        // overlaps it.
        assert!((three.x - c.radical_kern_before_degree).abs() < 1e-5);
        assert_eq!(find(&dl, '√')[0].x, 0.0);
        let raise = c.radical_degree_bottom_raise * (plain.ascent - plain.descent);
        assert!((three.y + raise).abs() < 1e-5);
    }

    #[test]
    fn binomials_have_no_rule_and_fixed_size_delimiters() {
        let dl = lay(r"\binom{a}{b}", Style::Text);
        assert!(dl.items.iter().all(|i| !matches!(i, Item::Rule(_))));
        // StubFont parentheses are 1.0 tall: \delim2 = 1.01, \delim1 = 2.39.
        assert!((find(&dl, '(')[0].scale - 1.01).abs() < 1e-5);
        let dl = lay(r"\binom{a}{b}", Style::Display);
        assert!((find(&dl, '(')[0].scale - 2.39).abs() < 1e-5);
    }

    #[test]
    fn dfrac_and_genfrac_override_style_and_rule() {
        assert_eq!(glyphs(&lay(r"\frac{a}{b}", Style::Text))[0].scale, 0.7);
        assert_eq!(glyphs(&lay(r"\dfrac{a}{b}", Style::Text))[0].scale, 1.0);
        let dl = lay(r"\genfrac{}{}{2pt}{}{a}{b}", Style::Text);
        assert!((rule(&dl).height - 0.2).abs() < 1e-5);
        // An explicit thickness is absolute: 2pt even in script style.
        let dl = lay(r"\genfrac{}{}{2pt}{2}{a}{b}", Style::Text);
        assert!((rule(&dl).height - 0.2).abs() < 1e-5);
        // The font's default thickness does scale.
        let dl = lay(r"\genfrac{}{}{}{2}{a}{b}", Style::Text);
        let c = MathConstants::default();
        assert!((rule(&dl).height - c.fraction_rule_thickness * 0.7).abs() < 1e-5);
    }

    #[test]
    fn assembly_repeats_extenders_and_spreads_the_overlap() {
        let font = AssemblyFont(StubFont::default());
        let ctx = Ctx::new(&font);
        // Two extenders reach at most 4 - 3 × 0.1 = 3.7 < 4.5; three reach 4.6.
        let b = ctx.stretch('(', 4.5, 1.0);
        assert_eq!(b.items().len(), 5);
        // The overlap (5 - 4.5) / 4 = 0.125 lies within [0.1, 0.3], so the
        // height is exact.
        assert!((b.ascent + b.descent - 4.5).abs() < 1e-5);
        let ys: Vec<f32> = b
            .items()
            .iter()
            .map(|i| match i {
                Item::Glyph(g) => g.y,
                Item::Rule(_) | Item::Path(_) => unreachable!(),
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[1] < w[0]), "stacked bottom to top");
        // The bottom part's ink (0.25 below its baseline) starts at the baseline.
        assert!((ys[0] + 0.25).abs() < 1e-5);
    }

    /// StubFont with OpenType cut-in kerns on one base glyph and on script
    /// `2`, and with wider script alternates when `ssty` is set.
    struct KernFont {
        stub: StubFont,
        base: u16,
        ssty: bool,
    }

    impl MathFont for KernFont {
        fn glyph(&self, ch: char) -> Option<GlyphMetrics> {
            self.stub.glyph(ch)
        }

        fn constants(&self) -> &MathConstants {
            self.stub.constants()
        }

        fn script_glyph(&self, ch: char, level: u8) -> Option<GlyphMetrics> {
            let mut m = self.stub.glyph(ch)?;
            if self.ssty {
                m.glyph_id = m.glyph_id.wrapping_add(u16::from(level) * 0x100);
                m.advance *= 1.0 + 0.1 * f32::from(level);
            }
            Some(m)
        }

        fn math_kern(&self, glyph_id: u16, corner: Corner, height: f32) -> f32 {
            use crate::font::kern_at;
            match (glyph_id, corner) {
                // Cut in at the top right above 0.5 em (a superscript moves
                // in near the base's top), and at the bottom right below 0.2.
                (id, Corner::TopRight) if id == self.base => kern_at(&[0.5], &[-0.1, 0.05], height),
                (id, Corner::BottomRight) if id == self.base => {
                    kern_at(&[0.2], &[-0.15, 0.0], height)
                }
                (id, Corner::BottomLeft) if id == u16::from(b'2') => -0.05,
                _ => 0.0,
            }
        }
    }

    fn kern_font(ssty: bool) -> KernFont {
        kern_font_on("V", ssty)
    }

    fn kern_font_on(base: &str, ssty: bool) -> KernFont {
        let base = glyphs(&lay(base, Style::Text))[0].glyph_id;
        KernFont {
            stub: StubFont::default(),
            base,
            ssty,
        }
    }

    #[test]
    fn math_kerns_move_scripts_into_the_corners_of_the_base() {
        let font = kern_font(false);
        let x_of = |src: &str, font: &dyn MathFont| -> Vec<f32> {
            glyphs(&layout(&parse(src).unwrap(), font, Style::Text))
                .iter()
                .map(|g| g.x)
                .collect()
        };
        // Superscript: measured at the base's top (0.68: +0.05) and at the
        // superscript's bottom (below 0.5: -0.1); the smaller wins, plus the
        // script's own bottom-left kern (-0.05 at scale 0.7).
        let plain = x_of("V^2", &StubFont::default());
        let kerned = x_of("V^2", &font);
        assert!(
            (kerned[1] - plain[1] - (-0.1 - 0.035)).abs() < 1e-5,
            "{kerned:?}"
        );
        // Subscript: at the base's bottom (0: -0.15) and the subscript's top.
        let plain = x_of("V_1", &StubFont::default());
        let kerned = x_of("V_1", &font);
        assert!((kerned[1] - plain[1] + 0.15).abs() < 1e-5, "{kerned:?}");
        // Other bases and scripts on boxes are not kerned.
        assert_eq!(x_of("W^1", &font), x_of("W^1", &StubFont::default()));
        assert_eq!(x_of("{VV}_1", &font), x_of("{VV}_1", &StubFont::default()));
        // A box base takes no kern; a box script takes the base's (XeTeX's
        // `script_g` is 0), not one of its own: the superscript's bottom is
        // below 0.5, so the base's kern there (-0.1) wins.
        assert_eq!(x_of("{VV}^2", &font), x_of("{VV}^2", &StubFont::default()));
        let plain = x_of(r"V^{\frac12}", &StubFont::default());
        let kerned = x_of(r"V^{\frac12}", &font);
        for (k, p) in kerned.iter().zip(&plain).skip(1) {
            assert!((k - p + 0.1).abs() < 1e-5, "{kerned:?}");
        }
    }

    #[test]
    fn math_kerns_apply_to_operators_centered_on_the_axis() {
        // \bigcup is moved onto the axis, so its glyph is not at the box's
        // baseline; its kerns are still looked up in the glyph's own heights.
        // The subscript's top is below 0.2 em in the glyph's coordinates.
        let font = kern_font_on(r"\bigcup", false);
        let x_of = |font: &dyn MathFont| -> Vec<f32> {
            glyphs(&layout(&parse(r"\bigcup_0").unwrap(), font, Style::Text))
                .iter()
                .map(|g| g.x)
                .collect()
        };
        let (plain, kerned) = (x_of(&StubFont::default()), x_of(&font));
        assert!(
            (kerned[1] - plain[1] + 0.15).abs() < 1e-5,
            "{plain:?} {kerned:?}"
        );
    }

    #[test]
    fn script_styles_use_the_fonts_script_alternates() {
        // Like TeX's cmmi7 and cmmi5: x^{x^x} uses three designs.
        let font = kern_font(true);
        let dl = layout(&parse("x^{x^x}").unwrap(), &font, Style::Text);
        let ids: Vec<u16> = glyphs(&dl).iter().map(|g| g.glyph_id).collect();
        let x = ids[0];
        assert_eq!(ids, [x, x + 0x100, x + 0x200]);
        // The alternates' own metrics are used: the superscript is wider.
        let plain = layout(
            &parse("x^{x^x}").unwrap(),
            &StubFont::default(),
            Style::Text,
        );
        assert!(dl.width > plain.width);
        // Operator names in scripts too.
        let dl = layout(&parse(r"a_{\max}").unwrap(), &font, Style::Text);
        assert!(glyphs(&dl)[1..].iter().all(|g| g.glyph_id >= 0x100));
    }

    #[test]
    fn extensible_arrows_stretch_to_their_labels() {
        // amsmath: the arrow is as wide as the widest label plus 5mu and 9mu
        // (script size), and the labels are limits above and below it.
        let plain = lay(r"\xrightarrow{}", Style::Text);
        let short = lay(r"\xrightarrow{a}", Style::Text);
        let long = lay(r"\xrightarrow{aaaaaaaaaa}", Style::Text);
        let label = lay("aaaaaaaaaa", Style::Script).width;
        assert!(
            long.width >= label + 14.0 / 18.0 * 0.7 - 1e-4,
            "{}",
            long.width
        );
        assert!(short.width >= plain.width - 1e-4);
        assert!(long.ascent > plain.ascent, "the label is above");
        let under = lay(r"\xleftarrow[b]{}", Style::Text);
        assert!(under.descent > plain.descent, "the label is below");
        // In a script the label is smaller, but it is measured in
        // \scriptstyle all the same, as amsmath measures it: the arrow is as
        // long (its own natural width is smaller).
        let in_script = lay(r"\xrightarrow{aaaaaaaaaa}", Style::Script);
        assert!(
            (in_script.width - long.width).abs() < 1e-4,
            "{}",
            in_script.width
        );
        // A \mathchoice in it measures as its script branch.
        let choice = r"\xrightarrow{\mathchoice{}{}{aaaaaaaaaa}{}}";
        assert!((lay(choice, Style::Script).width - long.width).abs() < 1e-4);
    }

    #[test]
    fn frames_choices_laps_rules_and_shifts() {
        // \fbox: 3pt of padding and a 0.4pt rule on every side.
        let inner = lay("x", Style::Text);
        let boxed = lay(r"\boxed{x}", Style::Text);
        assert!((boxed.width - (inner.width + 2.0 * 0.34)).abs() < 1e-4);
        let rules = boxed
            .items
            .iter()
            .filter(|i| matches!(i, Item::Rule(_)))
            .count();
        assert_eq!(rules, 4);
        // \makebox has no frame and takes its width.
        let made = lay(r"\makebox[3em]{x}", Style::Text);
        assert!((made.width - 3.0).abs() < 1e-4);
        assert!(made.items.iter().all(|i| matches!(i, Item::Glyph(_))));
        // \mathchoice picks by style.
        let choice = r"\mathchoice{a}{b}{c}{d}";
        let first = |dl: &DisplayList| glyphs(dl)[0].codepoint;
        assert_eq!(first(&lay(choice, Style::Display)), '\u{1D44E}');
        assert_eq!(first(&lay(choice, Style::Text)), '\u{1D44F}');
        let script = lay(&format!("x^{{{choice}}}"), Style::Text);
        assert_eq!(glyphs(&script)[1].codepoint, '\u{1D450}');
        // \rlap and \llap take no width.
        assert!(lay(r"\rlap{xyz}", Style::Text).width.abs() < 1e-6);
        let llap = lay(r"\llap{x}", Style::Text);
        assert!(glyphs(&llap)[0].x < 0.0);
        // \rule draws its box; \Space only takes its size.
        let rule = lay(r"\rule{1em}{0.5em}", Style::Text);
        assert!((rule.width - 1.0).abs() < 1e-6 && (rule.ascent - 0.5).abs() < 1e-6);
        assert!(lay(r"\Space{1em}{1em}{1em}", Style::Text).items.is_empty());
        // \raise moves the box up.
        let raised = lay(r"\raise.5em{x}", Style::Text);
        assert!((glyphs(&raised)[0].y + 0.5).abs() < 1e-6);
    }
}
