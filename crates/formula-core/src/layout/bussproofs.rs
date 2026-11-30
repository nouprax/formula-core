//! bussproofs' proof trees ([`Node::ProofTree`], [`Node::Inference`],
//! [`Node::Sequent`]), laid out as bussproofs.sty (1.1) builds them:
//! `\AxiomC`, `\buildConclusionC`, `\joinUnary`, `\joinBinary` and the
//! joins of more hypotheses, `\buildScoreLabels`, `\buildRootBottom`,
//! `\buildRootTop` and `\DisplayProof`. MathJax sets them as MathML tables
//! and moves them into place once they are measured (`balanceRules`).

use crate::ast::{AtomClass, Inference, Node, ProofLine, Span};

use crate::stack::{Frame, Out};

use super::{Ctx, LBox, Ms, rule};

/// `\ScoreOverhang`: how far a line goes past its formulas (4pt).
const SCORE_OVERHANG: f32 = 0.4;
/// `\extraVskip`: the space above and below a line (2pt).
const EXTRA_VSKIP: f32 = 0.2;
/// `\labelSpacing`: between a label and its line (3pt).
const LABEL_SPACING: f32 = 0.3;
/// `\defaultHypSeparation`: between hypotheses (`\hskip.2in`).
const HYP_SEPARATION: f32 = 1.4454;
/// `\hrule`'s height in `\ruleScoreFiller` (0.4pt).
const RULE: f32 = 0.04;
/// `\buildDoubleScore`: the second line `\raise2pt`.
const DOUBLE_RAISE: f32 = 0.2;
/// `\buildNoScore`: `\vbox{\vskip1pt}`.
const NO_SCORE: f32 = 0.1;
/// `\dashedScoreFiller`: `\hbox to2.8mm{\hss\vrule width1.4mm\hss}`.
const DASH_BOX: f32 = 0.796_68;
const DASH: f32 = 0.398_34;
/// `\dottedScoreFiller`: `\hbox to4pt{\hss.\hss}`.
const DOT_BOX: f32 = 0.4;
/// `\DisplayProof`'s `\lower` of a proof: half its height less 3pt.
const DISPLAY_RAISE: f32 = 0.3;

/// A proof as bussproofs.sty keeps it: its box (`\curBox`, whose baseline
/// is that of the last box in it) and, in it, where its line may start
/// and end (`\curScoreStart`, `\curScoreEnd`: its bottom formula and the
/// overhangs) and its center (`\curCenter`).
struct Proof {
    b: LBox,
    start: f32,
    end: f32,
    center: f32,
}

impl Proof {
    /// Moves the proof right by `d` (`\kernUpperBox`, `\kernLowerBox`).
    fn kern(&mut self, d: f32) {
        let mut b = LBox {
            width: self.b.width + d,
            ascent: self.b.ascent,
            descent: self.b.descent,
            ..LBox::default()
        };
        let inner = std::mem::take(&mut self.b);
        b.append(inner, d, 0.0);
        self.b = b;
        self.start += d;
        self.end += d;
        self.center += d;
    }
}

impl Ctx<'_> {
    /// `\DisplayProof`: the proofs of a `prooftree`, each lowered by half
    /// its height less 3pt (side by side, `\defaultHypSeparation` apart,
    /// if there are more than one: a badly specified tree, which
    /// bussproofs.sty reports and MathJax sets so).
    pub(super) async fn proof_tree(&self, proofs: &[Node], style: Ms) -> LBox {
        let s = self.scale(style);
        let mut out = LBox::default();
        for (i, node) in proofs.iter().enumerate() {
            let mut b = self.proof(node, style).await.b;
            b.raise(DISPLAY_RAISE * s - 0.5 * b.ascent);
            if i > 0 {
                out.width += HYP_SEPARATION * s;
            }
            out.ascent = out.ascent.max(b.ascent);
            out.descent = out.descent.max(b.descent);
            let (x, w) = (out.width, b.width);
            out.append(b, x, 0.0);
            out.width += w;
        }
        out
    }

    /// An inference or a sequent laid out on its own (as the proofs of a
    /// tree are).
    pub(super) async fn proof_box(&self, node: &Node, style: Ms) -> LBox {
        self.proof(node, style).await.b
    }

    /// The proof `node`: an inference, a sequent (`\Axiom$...$`), or a
    /// formula (`\AxiomC`).
    async fn proof(&self, node: &Node, style: Ms) -> Proof {
        // On the stack of calls, as a node's layout is (a tree's depth has
        // no bound).
        self.calls
            .call_with(|out| self.proof_frame(node, style, out))
            .await
    }

    /// [`Ctx::proof`]'s frame (made by a function of its own, as the proof
    /// calls `proof` for its premises).
    fn proof_frame<'b>(&'b self, node: &'b Node, style: Ms, out: Out<Proof>) -> Frame<'b> {
        self.calls.frame(|| async move {
            out.set(match node {
                Node::Inference(inference, _) => self.inference(inference, style).await,
                _ => self.proof_formula(node, style).await,
            })
        })
    }

    /// A formula with `\ScoreOverhang` on each side (`\AxiomC`,
    /// `\buildConclusionC`, and `\Axiom$...$`, `\buildConclusion` for a
    /// sequent), its center its middle plus `\ScoreOverhangLeft` (as
    /// bussproofs.sty computes it), or a sequent's at its `\fCenter`.
    async fn proof_formula(&self, node: &Node, style: Ms) -> Proof {
        let s = self.scale(style);
        let overhang = SCORE_OVERHANG * s;
        let (b, center) = match node {
            Node::Sequent(parts, _) => {
                let (b, center) = self.sequent_parts(parts, style).await;
                (b, center + overhang)
            }
            _ => {
                let b = self.node(node, style).await;
                let center = (b.width + 2.0 * overhang) / 2.0 + overhang;
                (b, center)
            }
        };
        let width = b.width + 2.0 * overhang;
        let mut out = LBox {
            width,
            ascent: b.ascent,
            descent: b.descent,
            ..LBox::default()
        };
        out.append(b, overhang, 0.0);
        Proof {
            b: out,
            start: 0.0,
            end: width,
            center,
        }
    }

    /// A sequent: `\hbox{$\mathord{left}\fCenter\mathord{\relax}$}`, then
    /// `\hbox{$right$}`; and where the first box ends, its center.
    async fn sequent_parts(&self, parts: &[Node; 3], style: Ms) -> (LBox, f32) {
        let [left, center, right] = parts;
        let ord = |body: &Node| Node::Atom {
            class: AtomClass::Ord,
            body: Box::new(body.clone()),
            span: Span::NONE,
        };
        let a = self
            .node(
                &Node::Row(
                    vec![
                        ord(left),
                        center.clone(),
                        ord(&Node::Row(Vec::new(), Span::NONE)),
                    ],
                    Span::NONE,
                ),
                style,
            )
            .await;
        let b = self.node(right, style).await;
        let split = a.width;
        let mut out = LBox {
            width: a.width + b.width,
            ascent: a.ascent.max(b.ascent),
            descent: a.descent.max(b.descent),
            ..LBox::default()
        };
        out.append(a, 0.0, 0.0);
        out.append(b, split, 0.0);
        (out, split)
    }

    /// [`Node::Sequent`] in a formula.
    pub(super) async fn sequent(&self, parts: &[Node; 3], style: Ms) -> LBox {
        self.sequent_parts(parts, style).await.0
    }

    /// An inference: its hypotheses joined (`\joinBinary` and the others,
    /// for more than one), then the conclusion put under or over them
    /// (`\joinUnary`).
    async fn inference(&self, inference: &Inference, style: Ms) -> Proof {
        let s = self.scale(style);
        let top = inference.root_at_top;
        let mut conclusion = self.proof_formula(&inference.conclusion, style).await;
        let mut hyps = self.hypotheses(&inference.premises, top, style).await;
        if inference.premises.len() > 1 {
            // Adjust the center of the hypotheses by how much the
            // conclusion is off-center.
            hyps.center += conclusion.center - 0.5 * (conclusion.start + conclusion.end);
        }
        // `\joinUnary`: align the centers.
        if hyps.center < conclusion.center {
            hyps.kern(conclusion.center - hyps.center);
        } else {
            conclusion.kern(hyps.center - conclusion.center);
        }
        let mut start = hyps.start.min(conclusion.start);
        let mut end = hyps.end.max(conclusion.end);
        // Room for the left label (`\myBoxLL`: the label, `\labelSpacing`).
        let left = match &inference.left {
            Some(n) => Some(self.node(n, style).await),
            None => None,
        };
        let right = match &inference.right {
            Some(n) => Some(self.node(n, style).await),
            None => None,
        };
        let spacing = LABEL_SPACING * s;
        let ll = left.as_ref().map_or(0.0, |b| b.width + spacing);
        if start < ll {
            let d = ll - start;
            hyps.kern(d);
            conclusion.kern(d);
            start += d;
            end += d;
        }
        let score = self.score(inference.line, end - start, style);
        let labeled = self.score_labels(score, (start, ll), (left, right), spacing);
        // `\buildRootBottom`, `\buildRootTop`: the boxes stacked, the line
        // `\extraVskip` from each, the labels free to overlap them.
        let gap = EXTRA_VSKIP * s;
        let (first, last) = if top {
            (conclusion.b, hyps.b)
        } else {
            (hyps.b, conclusion.b)
        };
        let mut b = LBox::default();
        // Downwards from the first box's baseline.
        let first_descent = first.descent;
        let score_top = first_descent + gap;
        let score_baseline = score_top + labeled.1;
        let last_baseline = score_baseline + labeled.2 + gap + last.ascent;
        b.width = first.width.max(labeled.0.width).max(last.width);
        b.ascent = first.ascent + last_baseline;
        b.descent = last.descent;
        // The box's baseline is the last box's.
        b.append(first, 0.0, -last_baseline);
        b.append(labeled.0, 0.0, score_baseline - last_baseline);
        b.append(last, 0.0, 0.0);
        Proof {
            b,
            start: conclusion.start,
            end: conclusion.end,
            center: conclusion.center,
        }
    }

    /// The hypotheses: one as it is; more side by side,
    /// `\defaultHypSeparation` apart, on a baseline (each `\lower`ed by
    /// its height, root at top), the line going from the first one's start
    /// to the last one's end and centered between them.
    async fn hypotheses(&self, premises: &[Node], top: bool, style: Ms) -> Proof {
        if let [premise] = premises {
            return self.proof(premise, style).await;
        }
        let sep = HYP_SEPARATION * self.scale(style);
        let mut out = LBox::default();
        let (mut start, mut end, mut center) = (0.0, 0.0, 0.0);
        for (i, premise) in premises.iter().enumerate() {
            let p = self.proof(premise, style).await;
            if i > 0 {
                out.width += sep;
            }
            let x = out.width;
            if i == 0 {
                start = p.start;
                center = p.center;
            }
            end = x + p.end;
            let dy = if top { p.b.ascent } else { 0.0 };
            out.ascent = out.ascent.max(p.b.ascent - dy);
            out.descent = out.descent.max(p.b.descent + dy);
            out.width += p.b.width;
            out.append(p.b, x, dy);
        }
        if premises.len() > 1 {
            center = 0.5 * (start + end);
        }
        Proof {
            b: out,
            start,
            end,
            center,
        }
    }

    /// `\buildScore`: the line, `width` long, as a box on its baseline:
    /// `\xleaders` of the filler, two of them a `\raise2pt` apart, or none
    /// (`\vbox{\vskip1pt}`, no wider than nothing).
    fn score(&self, line: ProofLine, width: f32, style: Ms) -> LBox {
        let s = self.scale(style);
        let t = RULE * s;
        let mut b = LBox {
            width,
            ascent: t,
            ..LBox::default()
        };
        match line {
            ProofLine::None => {
                return LBox {
                    ascent: NO_SCORE * s,
                    ..LBox::default()
                };
            }
            ProofLine::Solid => b.append(rule(0.0, -t, width, t), 0.0, 0.0),
            ProofLine::Double => {
                b.append(rule(0.0, -t, width, t), 0.0, 0.0);
                let raise = DOUBLE_RAISE * s;
                b.append(rule(0.0, -t - raise, width, t), 0.0, 0.0);
                b.ascent = t + raise;
            }
            ProofLine::Dashed => {
                for x in leaders(width, DASH_BOX * s) {
                    let x = x + (DASH_BOX - DASH) * s / 2.0;
                    b.append(rule(x, -t, DASH * s, t), 0.0, 0.0);
                }
            }
            ProofLine::Dotted => {
                let dot = self.glyph('.', style);
                b.ascent = dot.ascent;
                b.descent = dot.descent;
                for x in leaders(width, DOT_BOX * s) {
                    let x = x + (DOT_BOX * s - dot.width) / 2.0;
                    b.append(dot.clone(), x, 0.0);
                }
            }
        }
        b
    }

    /// `\buildScoreLabels`: the line `score` at `start`, the left label
    /// (`ll` wide with its `\labelSpacing`) before it and the right one
    /// after it, each lowered so that its middle is the line's; with the
    /// line's height and depth (the labels do not count).
    fn score_labels(
        &self,
        score: LBox,
        (start, ll): (f32, f32),
        (left, right): (Option<LBox>, Option<LBox>),
        spacing: f32,
    ) -> (LBox, f32, f32) {
        let (height, depth) = (score.ascent, score.descent);
        let mut out = LBox {
            width: start + score.width,
            ascent: height,
            descent: depth,
            ..LBox::default()
        };
        let lower = |b: &LBox| 0.5 * (b.ascent - b.descent - height + depth);
        if let Some(l) = left {
            let dy = lower(&l);
            out.append(l, start - ll, dy);
        }
        let x = start + score.width;
        out.append(score, start, 0.0);
        if let Some(r) = right {
            let dy = lower(&r);
            out.width = x + spacing + r.width;
            out.append(r, x + spacing, dy);
        }
        (out, height, depth)
    }
}

/// `\xleaders` of boxes `size` wide in `width`: where each starts, the
/// space left over spread evenly before, between and after them.
fn leaders(width: f32, size: f32) -> impl Iterator<Item = f32> {
    let n = if size > 0.0 && width >= size {
        (width / size).floor()
    } else {
        0.0
    };
    let spare = (width - n * size) / (n + 1.0);
    (0..n as usize).map(move |k| (k + 1) as f32 * spare + k as f32 * size)
}
