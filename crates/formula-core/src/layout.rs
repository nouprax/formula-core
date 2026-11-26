//! TeX-style math layout (simplified TeXbook Appendix G) driven by OpenType
//! `MATH` constants. Produces a [`DisplayList`].

use crate::ast::{AtomClass, Node};
use crate::display::{DisplayList, Glyph, IR_VERSION, Item, Rule};
use crate::font::{GlyphMetrics, MathConstants, MathFont};

/// TeX math styles. Cramped variants are not modelled yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// Display (block) math, e.g. `$$...$$`.
    Display,
    /// Inline math, e.g. `$...$`.
    #[default]
    Text,
    Script,
    ScriptScript,
}

impl Style {
    fn script(self) -> Style {
        match self {
            Style::Display | Style::Text => Style::Script,
            Style::Script | Style::ScriptScript => Style::ScriptScript,
        }
    }

    /// Style of a fraction's numerator and denominator.
    fn fraction(self) -> Style {
        match self {
            Style::Display => Style::Text,
            other => other.script(),
        }
    }

    fn is_script(self) -> bool {
        matches!(self, Style::Script | Style::ScriptScript)
    }
}

/// Lays out `node` in `style`.
pub fn layout(node: &Node, font: &dyn MathFont, style: Style) -> DisplayList {
    let ctx = Ctx {
        font,
        c: font.constants(),
    };
    let b = ctx.node(node, style);
    DisplayList {
        version: IR_VERSION,
        width: b.width,
        ascent: b.ascent,
        descent: b.descent,
        ink_left: b.ink.0.min(0.0),
        ink_right: b.ink.1.max(b.width),
        items: b.items,
    }
}

/// An intermediate box. Items are relative to the box's left baseline origin.
#[derive(Debug, Default)]
struct LBox {
    width: f32,
    ascent: f32,
    descent: f32,
    /// Italic correction of the box's last glyph, used to place superscripts.
    italic: f32,
    /// Horizontal ink extent `(left, right)` relative to the origin. Can lie
    /// outside `[0, width]`, e.g. for italic glyphs that overhang.
    ink: (f32, f32),
    items: Vec<Item>,
}

impl LBox {
    fn append(&mut self, mut other: LBox, dx: f32, dy: f32) {
        self.ink = (
            self.ink.0.min(other.ink.0 + dx),
            self.ink.1.max(other.ink.1 + dx),
        );
        for item in &mut other.items {
            item.translate(dx, dy);
        }
        self.items.append(&mut other.items);
    }
}

struct Ctx<'a> {
    font: &'a dyn MathFont,
    c: &'a MathConstants,
}

impl Ctx<'_> {
    fn scale(&self, style: Style) -> f32 {
        match style {
            Style::Display | Style::Text => 1.0,
            Style::Script => self.c.script_percent_scale_down,
            Style::ScriptScript => self.c.script_script_percent_scale_down,
        }
    }

    fn node(&self, node: &Node, style: Style) -> LBox {
        match node {
            Node::Symbol { ch, .. } => self.glyph(*ch, style),
            Node::Space(em) => LBox {
                width: em * self.scale(style),
                ..LBox::default()
            },
            Node::Row(items) => self.row(items, style),
            Node::Scripts { base, sup, sub } => {
                self.scripts(base, sup.as_deref(), sub.as_deref(), style)
            }
            Node::Frac { num, den } => self.frac(num, den, style),
            Node::Sqrt(body) => self.sqrt(body, style),
        }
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
            items: vec![Item::Glyph(Glyph {
                font: 0,
                glyph_id: m.glyph_id,
                codepoint: ch,
                x: 0.0,
                y: 0.0,
                scale,
            })],
        }
    }

    fn glyph(&self, ch: char, style: Style) -> LBox {
        self.glyph_scaled(ch, self.scale(style))
    }

    fn row(&self, nodes: &[Node], style: Style) -> LBox {
        let classes = effective_classes(nodes);
        let mu = self.scale(style) / 18.0;
        let mut out = LBox::default();
        let mut prev: Option<AtomClass> = None;
        for (node, class) in nodes.iter().zip(classes) {
            if let (Some(l), Some(r)) = (prev, class) {
                out.width += spacing_mu(l, r, style) * mu;
            }
            let b = self.node(node, style);
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            out.italic = b.italic;
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
            if class.is_some() {
                prev = class;
            }
        }
        out
    }

    fn scripts(&self, base: &Node, sup: Option<&Node>, sub: Option<&Node>, style: Style) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let base = self.node(base, style);
        let sup = sup.map(|n| self.node(n, style.script()));
        let sub = sub.map(|n| self.node(n, style.script()));

        let mut sup_shift = sup
            .as_ref()
            .map(|b| (c.superscript_shift_up * s).max(b.descent + c.superscript_bottom_min * s));
        let mut sub_shift = sub
            .as_ref()
            .map(|b| (c.subscript_shift_down * s).max(b.ascent - c.subscript_top_max * s));

        if let (Some(p), Some(b), Some(up), Some(down)) =
            (&sup, &sub, sup_shift.as_mut(), sub_shift.as_mut())
        {
            let gap = (*up - p.descent) - (b.ascent - *down);
            let min = c.sub_superscript_gap_min * s;
            if gap < min {
                *down += min - gap;
            }
        }

        let x = base.width;
        let italic = base.italic;
        let mut out = LBox {
            width: base.width,
            ascent: base.ascent,
            descent: base.descent,
            italic: 0.0,
            ink: (0.0, 0.0),
            items: Vec::new(),
        };
        out.append(base, 0.0, 0.0);
        let mut right = x;
        if let (Some(b), Some(up)) = (sup, sup_shift) {
            out.ascent = out.ascent.max(up + b.ascent);
            right = right.max(x + italic + b.width);
            out.append(b, x + italic, -up);
        }
        if let (Some(b), Some(down)) = (sub, sub_shift) {
            out.descent = out.descent.max(down + b.descent);
            right = right.max(x + b.width);
            out.append(b, x, down);
        }
        out.width = right + c.space_after_script * s;
        out
    }

    fn frac(&self, num: &Node, den: &Node, style: Style) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let display = style == Style::Display;
        let n = self.node(num, style.fraction());
        let d = self.node(den, style.fraction());

        let t = c.fraction_rule_thickness * s;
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
        let (gap_n, gap_d) = (gap_n * s, gap_d * s);

        // Heights measured upwards from the baseline.
        let rule_top = axis + t / 2.0;
        let rule_bottom = axis - t / 2.0;
        if (num_shift - n.descent) - rule_top < gap_n {
            num_shift = rule_top + gap_n + n.descent;
        }
        if rule_bottom - (d.ascent - den_shift) < gap_d {
            den_shift = gap_d + d.ascent - rule_bottom;
        }

        // TeX's \nulldelimiterspace on each side.
        let pad = 0.12 * s;
        let inner = n.width.max(d.width);
        let mut out = LBox {
            width: inner + 2.0 * pad,
            ascent: num_shift + n.ascent,
            descent: den_shift + d.descent,
            italic: 0.0,
            ink: (pad, pad + inner),
            items: vec![Item::Rule(Rule {
                x: pad,
                y: -rule_top,
                width: inner,
                height: t,
            })],
        };
        let (nx, dx) = (pad + (inner - n.width) / 2.0, pad + (inner - d.width) / 2.0);
        out.append(n, nx, -num_shift);
        out.append(d, dx, den_shift);
        out
    }

    fn sqrt(&self, body: &Node, style: Style) -> LBox {
        let c = self.c;
        let s = self.scale(style);
        let inner = self.node(body, style);
        let t = c.radical_rule_thickness * s;
        let gap = if style == Style::Display {
            c.radical_display_style_vertical_gap
        } else {
            c.radical_vertical_gap
        } * s;

        // Pick the smallest pre-built size variant tall enough for the body;
        // fall back to scaling the largest one.
        // TODO: MATH glyph assembly for radicals taller than every variant.
        let needed = inner.ascent + inner.descent + gap + t;
        let mut candidates = self.font.vertical_variants('√');
        if candidates.is_empty() {
            candidates.extend(self.font.glyph('√'));
        }
        let height = |m: &GlyphMetrics| (m.ascent + m.descent) * s;
        let radical = match candidates.iter().find(|m| height(m) >= needed) {
            Some(m) => self.glyph_box(*m, '√', s),
            None => match candidates.last() {
                Some(m) => {
                    let k = needed / height(m).max(f32::EPSILON);
                    self.glyph_box(*m, '√', s * k)
                }
                None => LBox::default(),
            },
        };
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
            items: vec![Item::Rule(Rule {
                x: surd_w,
                y: -rule_top,
                width: inner.width,
                height: t,
            })],
        };
        out.append(radical, 0.0, -lift);
        out.append(inner, surd_w, 0.0);
        out
    }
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

/// TeX inter-atom spacing in mu (1/18 em), TeXbook chapter 18.
fn spacing_mu(left: AtomClass, right: AtomClass, style: Style) -> f32 {
    use AtomClass::*;
    let tight = style.is_script();
    match (left, right) {
        (Ord, Op) | (Op, Ord) | (Op, Op) | (Close, Op) => 3.0,
        (Ord | Close, Bin) | (Bin, Ord | Op | Open) if !tight => 4.0,
        (Ord | Op | Close, Rel) | (Rel, Ord | Op | Open) if !tight => 5.0,
        (Punct, Ord | Op | Rel | Open | Close | Punct) if !tight => 3.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::StubFont;
    use crate::parser::parse;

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
        assert!((g[1].x - (0.5 + 4.0 * mu)).abs() < 1e-5);
        assert!((dl.width - (0.5 + 0.78 + 0.5 + 8.0 * mu)).abs() < 1e-5);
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
    fn ink_bounds_cover_italic_overhang() {
        // StubFont: italic V has advance 0.72 and italic correction 0.05.
        let dl = lay("V", Style::Text);
        assert!((dl.width - 0.72).abs() < 1e-5);
        assert!((dl.ink_right - 0.77).abs() < 1e-5);
        assert_eq!(dl.ink_left, 0.0);
        // Ink never shrinks the advance box.
        let dl = lay("a", Style::Text);
        assert!(dl.ink_right >= dl.width);
    }

    #[test]
    fn sqrt_covers_its_body() {
        let dl = lay(r"\sqrt{\frac{a}{b}}", Style::Display);
        let body = lay(r"\frac{a}{b}", Style::Display);
        assert!(dl.ascent > body.ascent);
        assert!(dl.descent >= body.descent);
        assert!(dl.width > body.width);
    }
}
