//! Comprehensive Phase-1 Kernel Unit, Algebraic-Law, Mock Mini-Grammar, Incremental,
//! and 200,000-Level `2 MiB`-Stack Stress Tests (`docs/parse-lsp-architecture.md`).

use std::sync::Arc;

use crate::compose::{ComposeCache, compose_root};
use crate::ir::{ChildItem, Frame, IrElement, ONE_EM, PaintToken};
use crate::parse::element::{
    BarrierMask, BodyStructure, DyckContribution, ElementAlgebra, ElementDispatch, ElementDoc,
    ElementId, ElementLspHooks, ElementRegistry, ElementRole, ElementSpec, GroupSplitRecord,
    LexMode, ModeMask, PackageSpec, PkgId, RoleTag, SemTokClass, SlotKind, SlotSpec, StyleMutation,
    TriggerPattern, TriggerSite, stacked_element,
};
use crate::parse::host::{
    AtomEntry, BindingDecl, Host, HostOpaqueRule, ScopeStyle, StopCond, StopOutcome,
};
use crate::parse::notice::{CodeUnit, ErrorId, NoticeSource, ParseHasher128, RelSpan};
use crate::parse::symbol::{GroupOpenTag, MacroShapeSummary, NamespaceId};
use crate::parse::tree::{
    BinTransducer, NodeFlags, NonScriptXfer, RedCursor, RowBoundarySummary, SyntaxChild,
    SyntaxChunk, SyntaxNode, SyntaxToken,
};
use crate::parse::{
    BindingEnv, BindingValue, CompactAtomText, LexAtomKind, MacroBodyPiece, ParseCache, TextRope,
    UserControlSeqDef, VirtualAtom, default_finalize_split, edit_parsed_formula, parse_batch,
    parse_full,
};
use crate::semantic::{
    ColPlacement, FontChoice, InferenceSpec, MathLevel, ProofLineSpec, SemAtomClass, SemLimits,
    SemanticItem, SemanticKind, SemanticNode,
};
use crate::symbols::Kind as SymKind;

// ============================================================================
// 1. 200,000-Level Iterative `Drop` & `PartialEq` on a `2 MiB` Thread Stack
// ============================================================================

#[test]
fn iterative_drop_and_partial_eq_survive_200k_levels_on_2mib_stack() {
    const DEPTH: usize = 200_000;

    let handle = std::thread::Builder::new()
        .name("parse-tree-200k-2mib".to_owned())
        .stack_size(2 << 20)
        .spawn(|| {
            fn build_chain(depth: usize, leaf_text: &str) -> Arc<SyntaxNode> {
                let leaf_tok = SyntaxToken::new(
                    LexAtomKind::CharTok,
                    RoleTag::ROOT,
                    SemTokClass::Plain,
                    leaf_text,
                );
                let leaf_chunk = SyntaxChunk::from_leaf_children(
                    vec![SyntaxChild::Token(leaf_tok)],
                    super::core::DyckSummary::neutral(),
                    BarrierMask::NONE,
                    0,
                    RowBoundarySummary::IDENTITY,
                    NodeFlags::NONE,
                );
                let mut cur = SyntaxNode::new(
                    ElementId(1),
                    RoleTag::ROOT,
                    LexMode::Math,
                    NodeFlags::ISOLATING_CONTAINER,
                    leaf_chunk,
                );
                for lvl in 0..depth {
                    let chunk = SyntaxChunk::from_leaf_children(
                        vec![SyntaxChild::Node(cur)],
                        super::core::DyckSummary::neutral(),
                        BarrierMask::NONE,
                        0,
                        RowBoundarySummary::IDENTITY,
                        NodeFlags::NONE,
                    );
                    cur = SyntaxNode::new(
                        ElementId(((lvl & 0x3FFF) as u16) + 1),
                        RoleTag::BODY,
                        LexMode::Math,
                        NodeFlags::ISOLATING_CONTAINER,
                        chunk,
                    );
                }
                cur
            }

            let tree_a1 = build_chain(DEPTH, "x");
            let tree_a2 = build_chain(DEPTH, "x");
            let tree_b = build_chain(DEPTH, "z");

            assert!(!Arc::ptr_eq(&tree_a1, &tree_a2));
            assert_eq!(tree_a1, tree_a2);
            assert_ne!(tree_a1, tree_b);

            let mut rope_a = TextRope::new();
            let seg = "a + α + ∑ + 𝔸 = 42\n".repeat(40);
            for _ in 0..64 {
                let end = rope_a.byte_len();
                rope_a = rope_a.edit(end..end, &seg);
            }
            let rope_b = TextRope::from_str_slice(&rope_a.slice_to_cow(0..rope_a.byte_len()));
            assert_eq!(rope_a, rope_b);

            drop(tree_a1);
            drop(tree_a2);
            drop(tree_b);
            drop(rope_a);
            drop(rope_b);
        })
        .expect("spawn 2 MiB stack thread");

    handle
        .join()
        .expect("200,000-deep Drop and PartialEq completed without stack overflow");
}

// ============================================================================
// 2. 4-Metric `TextRope` & $O(\log N)$ Bidirectional `CodeUnit` Conversions
// ============================================================================

#[test]
fn text_rope_4_metric_edits_and_bidirectional_code_unit_positions() {
    let line_template = "f(𝑥) = α + ∑_{i=0}^{n} 𝔸_i % 中🧪\nsecond_line\r\nthird(β, ∫)\n";
    let full_text = line_template.repeat(180);
    let mut rope = TextRope::from_str_slice(&full_text);

    assert_eq!(rope.byte_len() as usize, full_text.len());
    assert!(
        rope.chunks_in_range(0..rope.byte_len()).count() >= 4,
        "expected multi-leaf B-tree rope"
    );
    assert_eq!(rope.slice_to_cow(0..rope.byte_len()), full_text);

    fn oracle_byte_to_line_col(s: &str, byte_off: usize, unit: CodeUnit) -> (u32, u32) {
        let prefix = &s[..byte_off];
        let mut line = 0u32;
        let mut line_start = 0usize;
        for (idx, b) in prefix.bytes().enumerate() {
            if b == b'\n' {
                line += 1;
                line_start = idx + 1;
            }
        }
        let col_slice = &prefix[line_start..];
        let col = match unit {
            CodeUnit::Utf8 => col_slice.len() as u32,
            CodeUnit::Utf16 => col_slice.encode_utf16().count() as u32,
            CodeUnit::Utf32 => col_slice.chars().count() as u32,
        };
        (line, col)
    }

    let char_offsets: Vec<usize> = full_text
        .char_indices()
        .map(|(i, _)| i)
        .step_by(17)
        .chain(std::iter::once(full_text.len()))
        .collect();

    for &off in &char_offsets {
        for unit in [CodeUnit::Utf8, CodeUnit::Utf16, CodeUnit::Utf32] {
            let expected = oracle_byte_to_line_col(&full_text, off, unit);
            let actual = rope.byte_to_line_col(off as u32, unit);
            assert_eq!(
                actual, expected,
                "byte_to_line_col mismatch at byte {off} ({unit:?})"
            );
            let round_trip = rope.line_col_to_byte(actual.0, actual.1, unit);
            assert_eq!(
                round_trip, off as u32,
                "line_col_to_byte mismatch at {actual:?} ({unit:?})"
            );
        }
    }

    let mut model = full_text;
    let edits: &[(usize, usize, &str)] = &[
        (0, 0, r"\displaystyle "),
        (500, 1450, r"\frac{𝔸 + 🧪}{α_1 + ∫_0^1 x dx}"),
        (2100, 2100, "\n% inserted comment 中\n"),
    ];
    for &(s_approx, e_approx, ins) in edits {
        let mut s = s_approx.min(model.len());
        while !model.is_char_boundary(s) {
            s += 1;
        }
        let mut e = e_approx.max(s).min(model.len());
        while !model.is_char_boundary(e) {
            e += 1;
        }
        rope = rope.edit((s as u32)..(e as u32), ins);
        model.replace_range(s..e, ins);
        assert_eq!(rope.byte_len() as usize, model.len());
        assert_eq!(rope.slice_to_cow(0..rope.byte_len()), model);
    }

    let mut ts = model.len() - 12;
    while !model.is_char_boundary(ts) {
        ts += 1;
    }
    rope = rope.edit((ts as u32)..(model.len() as u32), " + z_99");
    model.replace_range(ts..model.len(), " + z_99");
    assert_eq!(rope.slice_to_cow(0..rope.byte_len()), model);

    let mut rs = 300usize;
    while !model.is_char_boundary(rs) {
        rs += 1;
    }
    let mut re = 2500usize;
    while !model.is_char_boundary(re) {
        re += 1;
    }
    let collected: String = rope.chunks_in_range((rs as u32)..(re as u32)).collect();
    assert_eq!(collected, &model[rs..re]);
}

// ============================================================================
// 3. Associative Monoid Laws & $O(\log N)$ B-Tree `RowBoundarySummary` Queries
// ============================================================================

#[test]
fn dyck_and_row_boundary_monoids_are_strictly_associative_and_queryable() {
    use super::core::DyckSummary;
    use crate::parse::symbol::SymbolId;

    let samples = [
        DyckSummary::neutral(),
        DyckSummary::open(GroupOpenTag::Brace),
        DyckSummary::close(GroupOpenTag::Brace),
        DyckSummary::open(GroupOpenTag::LeftRight),
        DyckSummary::close(GroupOpenTag::LeftRight),
        DyckSummary::open(GroupOpenTag::BeginGroup),
        DyckSummary::close(GroupOpenTag::BeginGroup),
        DyckSummary::open(GroupOpenTag::Env(SymbolId(1))),
        DyckSummary::close(GroupOpenTag::Env(SymbolId(1))),
        DyckSummary::close(GroupOpenTag::Env(SymbolId(2))),
        DyckSummary::crossed(),
    ];

    for a in &samples {
        assert_eq!(a.combine(&DyckSummary::neutral()), *a);
        assert_eq!(DyckSummary::neutral().combine(a), *a);
        for b in &samples {
            for c in &samples {
                let lhs = a.combine(b).combine(c);
                let rhs = a.combine(&b.combine(c));
                assert_eq!(
                    lhs, rhs,
                    "DyckSummary non-associative for {a:?}, {b:?}, {c:?}"
                );
            }
        }
    }

    let bins = [
        BinTransducer::Id,
        BinTransducer::Not,
        BinTransducer::ConstFalse,
        BinTransducer::ConstTrue,
    ];
    for a in bins {
        for b in bins {
            for c in bins {
                let lhs = a.then(b).then(c);
                let rhs = a.then(b.then(c));
                assert_eq!(lhs, rhs);
                for init in [false, true] {
                    assert_eq!(lhs.eval(init), c.eval(b.eval(a.eval(init))));
                }
            }
        }
    }

    let nss = [
        NonScriptXfer::Pass,
        NonScriptXfer::Clear,
        NonScriptXfer::Set,
    ];
    for a in nss {
        for b in nss {
            for c in nss {
                let lhs = a.then(b).then(c);
                let rhs = a.then(b.then(c));
                assert_eq!(lhs, rhs);
                for init in [false, true] {
                    assert_eq!(lhs.eval(init), c.eval(b.eval(a.eval(init))));
                }
            }
        }
    }

    let make_sym = |ch: char, cls: SemAtomClass| SemanticItem {
        rel_src_start: 0,
        src_len: 1,
        node: Arc::new(SemanticNode::new(
            1,
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: ch,
                font: FontChoice::DefaultMath,
                bold_mode: false,
                in_text: false,
                class: cls,
            },
        )),
    };
    let nonscript_item = SemanticItem {
        rel_src_start: 0,
        src_len: 10,
        node: Arc::new(SemanticNode::new(
            10,
            SemanticKind::StyleChange {
                style: None,
                cramped: None,
                scale_factor: None,
                ink: None,
                non_script: true,
            },
        )),
    };

    let mut leaves = Vec::new();
    for idx in 0..40u32 {
        let (tok_str, items) = match idx {
            17 => (
                "x",
                vec![make_sym('x', SemAtomClass::Ord), nonscript_item.clone()],
            ),
            18 => ("+", vec![make_sym('+', SemAtomClass::Bin)]),
            19 => ("=", vec![make_sym('=', SemAtomClass::Rel)]),
            _ => ("a", vec![make_sym('a', SemAtomClass::Ord)]),
        };
        let tok = SyntaxToken::new(
            LexAtomKind::CharTok,
            RoleTag::ROOT,
            SemTokClass::Plain,
            tok_str,
        );
        leaves.push(SyntaxChunk::from_leaf_children(
            vec![SyntaxChild::Token(tok)],
            DyckSummary::neutral(),
            BarrierMask::NONE,
            0,
            RowBoundarySummary::from_semantic_items(&items),
            NodeFlags::NONE,
        ));
    }
    let tree = SyntaxChunk::build_tree(leaves);
    assert!(tree.height() >= 1);

    assert_eq!(
        tree.query_row_boundary_at(0, 1, MathLevel::Disp),
        (false, false, false)
    );
    assert_eq!(
        tree.query_row_boundary_at(18, 1, MathLevel::Disp),
        (true, true, true)
    );
}

// ============================================================================
// 4. Stateless Mock Mini-Grammar (`ElementRegistry` Outside `parse::core`!)
// ============================================================================

const PKG_BASE: PkgId = PkgId(0);
const PKG_EXT: PkgId = PkgId(1);

const ID_BRACE_GROUP: ElementId = ElementId(16);
const ID_BEGINGROUP: ElementId = ElementId(17);
const ID_ENDGROUP: ElementId = ElementId(18);
const ID_FRAC: ElementId = ElementId(19);
const ID_SQRT: ElementId = ElementId(20);
const ID_LEFT: ElementId = ElementId(21);
const ID_MIDDLE: ElementId = ElementId(22);
const ID_RIGHT: ElementId = ElementId(23);
const ID_OVER: ElementId = ElementId(24);
const ID_CHOOSE: ElementId = ElementId(25);
const ID_STYLE_SWITCH: ElementId = ElementId(26);
const ID_COLOR_SWITCH: ElementId = ElementId(27);
const ID_SUP_SUB: ElementId = ElementId(28);
const ID_PRIME: ElementId = ElementId(29);
const ID_LIMITS: ElementId = ElementId(30);
const ID_VERB: ElementId = ElementId(31);
const ID_DEF: ElementId = ElementId(32);
const ID_LET: ElementId = ElementId(33);
const ID_ALPHA: ElementId = ElementId(34);
const ID_SUM: ElementId = ElementId(35);
const ID_PROOF_CMD: ElementId = ElementId(36);
const ID_EXT_CMD: ElementId = ElementId(37);

#[derive(Debug, Default)]
struct MockProofState {
    stack: Vec<SemanticItem>,
}

const RED_PAINT: PaintToken = PaintToken::FixedSrgb(0xFF, 0x00, 0x00, 0xFF);
const BLUE_PAINT: PaintToken = PaintToken::FixedSrgb(0x00, 0x00, 0xFF, 0xFF);

const FRAC_SLOTS: &[SlotSpec] = &[
    SlotSpec {
        role: RoleTag::ARG_0,
        name: "num",
        kind: SlotKind::MandMath,
        optional: false,
    },
    SlotSpec {
        role: RoleTag::ARG_1,
        name: "den",
        kind: SlotKind::MandMath,
        optional: false,
    },
];

const SQRT_SLOTS: &[SlotSpec] = &[
    SlotSpec {
        role: RoleTag::OPT_0,
        name: "deg",
        kind: SlotKind::OptBracket,
        optional: true,
    },
    SlotSpec {
        role: RoleTag::ARG_0,
        name: "body",
        kind: SlotKind::MandMath,
        optional: false,
    },
];

const SCRIPT_SLOT: &[SlotSpec] = &[SlotSpec {
    role: RoleTag::ARG_0,
    name: "script",
    kind: SlotKind::MandMath,
    optional: false,
}];

const fn frac_child_style(parent: ScopeStyle, is_den: bool) -> ScopeStyle {
    let next_lvl = match parent.math_level {
        MathLevel::Disp => MathLevel::Inline,
        MathLevel::Inline => MathLevel::Script,
        MathLevel::Script | MathLevel::SubScript => MathLevel::SubScript,
    };
    ScopeStyle {
        math_level: next_lvl,
        cramped: parent.cramped || is_den,
        non_script_pending: false,
        ..parent
    }
}

async fn parse_mock_brace_group(
    host: &mut Host<'_, '_>,
    _site: TriggerSite,
) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_BRACE_GROUP, RoleTag::ROOT, LexMode::Math);
    let open_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    let (mut items, out) = host
        .parse_group_until(
            StopCond::ClosingTag(GroupOpenTag::Brace),
            LexMode::Math,
            true,
        )
        .await;
    let end_rel = match out {
        StopOutcome::Closed(sp) => sp.end(),
        _ => items
            .last()
            .map_or(open_sp.end(), |it| it.rel_src_start + it.src_len),
    };
    let span = RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start));
    for it in &mut items {
        it.rel_src_start = it.rel_src_start.saturating_sub(span.rel_start);
    }
    let node = Arc::new(SemanticNode::new(
        span.len,
        if items.is_empty() {
            SemanticKind::Placeholder
        } else {
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: true,
                edit_zone: true,
            }
        },
    ));
    host.close_container_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node,
    })
}

async fn parse_mock_begingroup(
    host: &mut Host<'_, '_>,
    _site: TriggerSite,
) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_BEGINGROUP, RoleTag::ROOT, LexMode::Math);
    let open_sp = host.eat_atom_with_dyck(
        RoleTag::OPEN,
        SemTokClass::BuiltinCommand,
        super::core::DyckSummary::open(GroupOpenTag::BeginGroup),
    );
    let (mut items, out) = host
        .parse_group_until(
            StopCond::ClosingTag(GroupOpenTag::BeginGroup),
            LexMode::Math,
            true,
        )
        .await;
    let end_rel = match out {
        StopOutcome::Closed(sp) => sp.end(),
        _ => items
            .last()
            .map_or(open_sp.end(), |it| it.rel_src_start + it.src_len),
    };
    let span = RelSpan::new(open_sp.rel_start, end_rel.saturating_sub(open_sp.rel_start));
    for it in &mut items {
        it.rel_src_start = it.rel_src_start.saturating_sub(span.rel_start);
    }
    let node = Arc::new(SemanticNode::new(
        span.len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    host.close_container_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: span.rel_start,
        src_len: span.len,
        node,
    })
}

fn parse_misplaced_closer(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let (err_id, msg) = if site.elem_id == ID_RIGHT {
        (
            ErrorId::MISSING_LEFT_EXTRA_RIGHT,
            "Extra \\right or missing \\left",
        )
    } else if site.elem_id == ID_MIDDLE {
        (ErrorId::EXTRA_MIDDLE, "Extra \\middle")
    } else {
        (ErrorId::EXTRA_CLOSE_LOOKING, "Extra \\endgroup")
    };
    host.emit_strict_error(err_id, msg, sp, sp.end());
    host.close_node(m, None);
    None
}

async fn parse_mock_frac(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_FRAC, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let st = host.active_style();
    let num = host
        .parse_math_field(&FRAC_SLOTS[0], "\\frac", Some(frac_child_style(st, false)))
        .await;
    let den = host
        .parse_math_field(&FRAC_SLOTS[1], "\\frac", Some(frac_child_style(st, true)))
        .await;
    let total = cmd_sp
        .cover(RelSpan::new(num.rel_src_start, num.src_len))
        .cover(RelSpan::new(den.rel_src_start, den.src_len));
    let mut num_rebased = num;
    num_rebased.rel_src_start = num_rebased.rel_src_start.saturating_sub(total.rel_start);
    let mut den_rebased = den;
    den_rebased.rel_src_start = den_rebased.rel_src_start.saturating_sub(total.rel_start);

    let frac_ink = (st.ink != PaintToken::Inherit).then_some(st.ink);
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Frac {
            num: num_rebased,
            den: den_rebased,
            rule_thickness: None,
            forced_style: None,
            size_factor: None,
            frac_ink,
            open_delim: None,
            close_delim: None,
            num_align: ColPlacement::Mid,
            den_align: ColPlacement::Mid,
            nice: false,
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
}

async fn parse_mock_sqrt(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_SQRT, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let deg_opt = host.parse_opt_bracket(&SQRT_SLOTS[0]).await;
    let body = host.parse_math_field(&SQRT_SLOTS[1], "\\sqrt", None).await;
    let mut total = cmd_sp.cover(RelSpan::new(body.rel_src_start, body.src_len));
    let deg = deg_opt.map(|mut br| {
        total = total.cover(br.full_span);
        for it in &mut br.items {
            it.rel_src_start = it.rel_src_start.saturating_sub(br.full_span.rel_start);
        }
        let n = Arc::new(SemanticNode::new(
            br.full_span.len,
            SemanticKind::Row {
                items: br.items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        ));
        SemanticItem {
            rel_src_start: br.full_span.rel_start.saturating_sub(total.rel_start),
            src_len: br.full_span.len,
            node: n,
        }
    });
    let mut body_rebased = body;
    body_rebased.rel_src_start = body_rebased.rel_src_start.saturating_sub(total.rel_start);
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Radical {
            deg,
            body: body_rebased,
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
}

fn read_mock_delim_char(host: &mut Host<'_, '_>, caller: &str) -> (Option<char>, RelSpan) {
    host.skip_trivia();
    let Some(p) = host.peek_atom(0) else {
        let sp = RelSpan::new(0, 0);
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            format!("Missing delimiter for {caller}"),
            sp,
            0,
        );
        return (None, sp);
    };
    let ch = p.text.chars().next().unwrap_or('.');
    let sp = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
    ((ch != '.').then_some(ch), sp)
}

fn wrap_segment_row(mut items: Vec<SemanticItem>, seg_start: u32, seg_end: u32) -> SemanticItem {
    let seg_len = seg_end.saturating_sub(seg_start);
    for it in &mut items {
        it.rel_src_start = it.rel_src_start.saturating_sub(seg_start);
    }
    SemanticItem {
        rel_src_start: seg_start,
        src_len: seg_len,
        node: Arc::new(SemanticNode::new(
            seg_len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: false,
                edit_zone: true,
            },
        )),
    }
}

async fn parse_mock_left_right(
    host: &mut Host<'_, '_>,
    _site: TriggerSite,
) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_LEFT, RoleTag::ROOT, LexMode::Math);
    let left_sp = host.eat_atom_with_dyck(
        RoleTag::OPEN,
        SemTokClass::BuiltinCommand,
        super::core::DyckSummary::open(GroupOpenTag::LeftRight),
    );
    let (open_delim, open_d_sp) = read_mock_delim_char(host, "\\left");
    let open_total = left_sp.cover(open_d_sp);

    let entry_st = host.active_style();
    let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, true, false);
    let mut cur_seg_start = open_total.end();
    let mut segments: Vec<SemanticItem> = Vec::new();
    let mut raw_middles: Vec<(Option<char>, RelSpan)> = Vec::new();
    let close_delim;
    let close_total;

    loop {
        let outcome = host
            .continue_group_until(StopCond::ClosingOrBarrier {
                closing: Some(GroupOpenTag::LeftRight),
                barriers: BarrierMask::MIDDLE,
            })
            .await;

        match outcome {
            StopOutcome::Barrier {
                span: mid_cmd_sp, ..
            } => {
                let (seg_items, _pre_cut_style) = host.finish_middle_segment();
                segments.push(wrap_segment_row(
                    seg_items,
                    cur_seg_start,
                    mid_cmd_sp.rel_start,
                ));
                let (mid_ch, mid_d_sp) = read_mock_delim_char(host, "\\middle");
                let mid_full = mid_cmd_sp.cover(mid_d_sp);
                raw_middles.push((mid_ch, mid_full));
                cur_seg_start = mid_full.end();
            }
            StopOutcome::Closed(right_cmd_sp) => {
                let tail_items = host.exit_scoped_group(prev_mode, true);
                segments.push(wrap_segment_row(
                    tail_items,
                    cur_seg_start,
                    right_cmd_sp.rel_start,
                ));
                let (cd, cd_sp) = read_mock_delim_char(host, "\\right");
                close_delim = cd;
                close_total = right_cmd_sp.cover(cd_sp);
                break;
            }
            StopOutcome::UnclosedRecovered { at_rel, .. } => {
                let tail_items = host.exit_scoped_group(prev_mode, true);
                segments.push(wrap_segment_row(tail_items, cur_seg_start, at_rel));
                close_delim = None;
                close_total = RelSpan::new(at_rel, 0);
                break;
            }
            StopOutcome::Eof => {
                let tail_items = host.exit_scoped_group(prev_mode, true);
                let end_at = tail_items
                    .last()
                    .map_or(cur_seg_start, |l| l.rel_src_start + l.src_len);
                segments.push(wrap_segment_row(tail_items, cur_seg_start, end_at));
                close_delim = None;
                close_total = RelSpan::new(end_at, 0);
                break;
            }
        }
    }

    let total = open_total.cover(close_total);
    for seg in &mut segments {
        seg.rel_src_start = seg.rel_src_start.saturating_sub(total.rel_start);
    }
    let middles: Vec<(Option<char>, u32, u32)> = raw_middles
        .into_iter()
        .map(|(ch, sp)| (ch, sp.rel_start.saturating_sub(total.rel_start), sp.len))
        .collect();

    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::DelimGroup {
            open_delim,
            open_span: (
                open_total.rel_start.saturating_sub(total.rel_start),
                open_total.len,
            ),
            segments: segments.into(),
            middles: middles.into(),
            close_delim,
            close_span: (
                close_total.rel_start.saturating_sub(total.rel_start),
                close_total.len,
            ),
        },
    ));
    host.close_container_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
}

fn parse_mock_over(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(site.elem_id, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let is_choose = site.elem_id == ID_CHOOSE;
    let rec = GroupSplitRecord {
        elem_id: site.elem_id,
        span: sp,
        open_delim: is_choose.then_some('('),
        close_delim: is_choose.then_some(')'),
        rule_thickness: is_choose.then_some(crate::semantic::SemDim::ZERO),
    };
    let name = if is_choose { "\\choose" } else { "\\over" };
    let _ = host.record_group_split(rec, name);
    host.close_node(m, None);
    None
}

fn parse_mock_style_switch(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_STYLE_SWITCH, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let mutation = match site.trigger_idx {
        0 => StyleMutation::MathStyle {
            level: MathLevel::Disp,
            cramped: Some(false),
        },
        1 => StyleMutation::MathStyle {
            level: MathLevel::Script,
            cramped: Some(false),
        },
        2 => StyleMutation::NonScript,
        3 => StyleMutation::Font(FontChoice::Roman),
        _ => StyleMutation::SizeScale((ONE_EM * 6) / 5),
    };
    host.push_style_switch(mutation, sp);
    host.close_node(m, None);
    None
}

async fn parse_mock_color_switch(
    host: &mut Host<'_, '_>,
    _site: TriggerSite,
) -> Option<SemanticItem> {
    let m = host.open_node(ID_COLOR_SWITCH, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.skip_trivia();
    let mut name = String::new();
    let mut total_sp = cmd_sp;
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::OpenBrace)
    {
        let ob = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        total_sp = total_sp.cover(ob);
        while let Some(p) = host.peek_raw_atom(0) {
            if p.kind == LexAtomKind::CloseBrace {
                let cb = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                total_sp = total_sp.cover(cb);
                break;
            }
            name.push_str(p.text);
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::ColorName);
            total_sp = total_sp.cover(sp);
        }
    }
    let paint = match name.trim() {
        "red" => RED_PAINT,
        "blue" => BLUE_PAINT,
        _ => PaintToken::Inherit,
    };
    host.push_style_switch(StyleMutation::Ink(paint), total_sp);
    host.close_node(m, None);
    None
}

fn empty_base_item(rel_start: u32) -> SemanticItem {
    SemanticItem {
        rel_src_start: rel_start,
        src_len: 0,
        node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
    }
}

fn combine_prime_and_sup(prime: SemanticItem, sup: SemanticItem) -> SemanticItem {
    let total_start = prime.rel_src_start.min(sup.rel_src_start);
    let total_end = (prime.rel_src_start + prime.src_len).max(sup.rel_src_start + sup.src_len);
    let total_len = total_end.saturating_sub(total_start);
    let mut p = prime;
    p.rel_src_start = p.rel_src_start.saturating_sub(total_start);
    let mut s = sup;
    s.rel_src_start = s.rel_src_start.saturating_sub(total_start);
    SemanticItem {
        rel_src_start: total_start,
        src_len: total_len,
        node: Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: Arc::from([p, s]),
                is_brace_scope: false,
                edit_zone: false,
            },
        )),
    }
}

async fn parse_mock_sup_sub(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_sup = site.trigger_idx == 0;
    let m = host.open_node(ID_SUP_SUB, RoleTag::ROOT, LexMode::Math);
    let op_sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);
    let st = host.active_style();
    let child_style = st.script_child(!is_sup);
    let arg = host
        .parse_math_field(
            &SCRIPT_SLOT[0],
            if is_sup { "^" } else { "_" },
            Some(child_style),
        )
        .await;

    let mut prev = host
        .pop_preceding_atom()
        .unwrap_or_else(|| AtomEntry::plain(empty_base_item(op_sp.rel_start)));

    let (base_it, mut cur_sup, mut cur_sub, mut keep_open_prime) = match &prev.item.node.kind {
        SemanticKind::Scripts {
            base,
            sup,
            sub,
            is_prescript: false,
        } => {
            let open_p = prev.prime_sup_open.take();
            let base_abs = SemanticItem {
                rel_src_start: prev.item.rel_src_start + base.rel_src_start,
                src_len: base.src_len,
                node: Arc::clone(&base.node),
            };
            let sup_abs = if open_p.is_some() {
                None
            } else {
                sup.as_ref().map(|s| SemanticItem {
                    rel_src_start: prev.item.rel_src_start + s.rel_src_start,
                    src_len: s.src_len,
                    node: Arc::clone(&s.node),
                })
            };
            let sub_abs = sub.as_ref().map(|s| SemanticItem {
                rel_src_start: prev.item.rel_src_start + s.rel_src_start,
                src_len: s.src_len,
                node: Arc::clone(&s.node),
            });
            (base_abs, sup_abs, sub_abs, open_p)
        }
        _ => (prev.item, None, None, prev.prime_sup_open.take()),
    };

    if is_sup {
        if let Some(open_p) = keep_open_prime.take() {
            cur_sup = Some(combine_prime_and_sup(open_p, arg.clone()));
        } else if cur_sup.is_some() {
            host.emit_strict_error(
                ErrorId::DOUBLE_EXPONENT,
                "Double exponent: use braces to clarify",
                op_sp,
                op_sp.rel_start,
            );
        } else {
            cur_sup = Some(arg.clone());
        }
    } else if cur_sub.is_some() {
        host.emit_strict_error(
            ErrorId::DOUBLE_SUBSCRIPTS,
            "Double subscripts: use braces to clarify",
            op_sp,
            op_sp.rel_start,
        );
    } else {
        cur_sub = Some(arg.clone());
    }

    let mut total = RelSpan::new(base_it.rel_src_start, base_it.src_len)
        .cover(op_sp)
        .cover(RelSpan::new(arg.rel_src_start, arg.src_len));
    if let Some(ref s) = cur_sup {
        total = total.cover(RelSpan::new(s.rel_src_start, s.src_len));
    }
    if let Some(ref s) = cur_sub {
        total = total.cover(RelSpan::new(s.rel_src_start, s.src_len));
    }
    if let Some(ref p) = keep_open_prime {
        total = total.cover(RelSpan::new(p.rel_src_start, p.src_len));
    }

    let effective_sup = cur_sup.or_else(|| keep_open_prime.clone());
    let rebase = |mut it: SemanticItem| {
        it.rel_src_start = it.rel_src_start.saturating_sub(total.rel_start);
        it
    };
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Scripts {
            base: rebase(base_it),
            sup: effective_sup.map(rebase),
            sub: cur_sub.map(rebase),
            is_prescript: false,
        },
    ));
    host.close_node(m, Some(&node));
    host.push_atom_entry(AtomEntry {
        item: SemanticItem {
            rel_src_start: total.rel_start,
            src_len: total.len,
            node,
        },
        prime_sup_open: keep_open_prime,
    });
    None
}

fn parse_mock_prime(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_PRIME, RoleTag::ROOT, LexMode::Math);
    let mut prime_sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);
    let mut count = 1usize;
    while host.peek_atom(0).is_some_and(|p| p.text == "'") {
        let sp = host.eat_atom(RoleTag::CMD, SemTokClass::Operator);
        prime_sp = prime_sp.cover(sp);
        count += 1;
    }

    let prime_ch = match count {
        1 => '\u{2032}',
        2 => '\u{2033}',
        _ => '\u{2034}',
    };
    let prime_item = SemanticItem {
        rel_src_start: prime_sp.rel_start,
        src_len: prime_sp.len,
        node: Arc::new(SemanticNode::new(
            prime_sp.len,
            SemanticKind::Sym {
                raw_ch: '\'',
                styled_ch: prime_ch,
                font: FontChoice::DefaultMath,
                bold_mode: false,
                in_text: false,
                class: SemAtomClass::Ord,
            },
        )),
    };

    let prev = host
        .pop_preceding_atom()
        .unwrap_or_else(|| AtomEntry::plain(empty_base_item(prime_sp.rel_start)));

    if let SemanticKind::Scripts {
        sup: Some(_),
        is_prescript: false,
        ..
    } = &prev.item.node.kind
        && prev.prime_sup_open.is_none()
    {
        host.emit_strict_error(
            ErrorId::DOUBLE_EXPONENT_PRIME,
            "Prime causes double exponent: use braces to clarify",
            prime_sp,
            prime_sp.rel_start,
        );
        host.close_node(m, None);
        host.push_atom_entry(prev);
        return None;
    }

    let (base_it, cur_sub) = match &prev.item.node.kind {
        SemanticKind::Scripts {
            base,
            sub,
            is_prescript: false,
            ..
        } => (
            SemanticItem {
                rel_src_start: prev.item.rel_src_start + base.rel_src_start,
                src_len: base.src_len,
                node: Arc::clone(&base.node),
            },
            sub.as_ref().map(|s| SemanticItem {
                rel_src_start: prev.item.rel_src_start + s.rel_src_start,
                src_len: s.src_len,
                node: Arc::clone(&s.node),
            }),
        ),
        _ => (prev.item, None),
    };

    let merged_prime = match prev.prime_sup_open {
        Some(old_p) => combine_prime_and_sup(old_p, prime_item),
        None => prime_item,
    };

    let mut total = RelSpan::new(base_it.rel_src_start, base_it.src_len).cover(RelSpan::new(
        merged_prime.rel_src_start,
        merged_prime.src_len,
    ));
    if let Some(ref s) = cur_sub {
        total = total.cover(RelSpan::new(s.rel_src_start, s.src_len));
    }
    let rebase = |mut it: SemanticItem| {
        it.rel_src_start = it.rel_src_start.saturating_sub(total.rel_start);
        it
    };
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Scripts {
            base: rebase(base_it),
            sup: Some(rebase(merged_prime.clone())),
            sub: cur_sub.map(rebase),
            is_prescript: false,
        },
    ));
    host.close_node(m, Some(&node));
    host.push_atom_entry(AtomEntry {
        item: SemanticItem {
            rel_src_start: total.rel_start,
            src_len: total.len,
            node,
        },
        prime_sup_open: Some(merged_prime),
    });
    None
}

fn parse_mock_limits(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_LIMITS, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let target_lim = if site.trigger_idx == 0 {
        SemLimits::AboveBelow
    } else {
        SemLimits::Side
    };

    let Some(prev) = host.pop_preceding_atom() else {
        host.emit_strict_error(
            ErrorId::MISPLACED_LIMITS,
            "\\limits is allowed only on operators",
            sp,
            sp.rel_start,
        );
        host.close_node(m, None);
        return None;
    };

    match &prev.item.node.kind {
        SemanticKind::OpAtom {
            large_ch,
            small_ch,
            label,
            body,
            ..
        } => {
            let total = RelSpan::new(prev.item.rel_src_start, prev.item.src_len).cover(sp);
            let node = Arc::new(SemanticNode::new(
                total.len,
                SemanticKind::OpAtom {
                    large_ch: *large_ch,
                    small_ch: *small_ch,
                    label: label.clone(),
                    body: body.clone(),
                    limits: target_lim,
                },
            ));
            host.close_node(m, Some(&node));
            host.push_item(SemanticItem {
                rel_src_start: total.rel_start,
                src_len: total.len,
                node,
            });
        }
        _ => {
            host.emit_strict_error(
                ErrorId::MISPLACED_LIMITS,
                "\\limits is allowed only on operators",
                sp,
                sp.rel_start,
            );
            host.close_node(m, None);
            host.push_atom_entry(prev);
        }
    }
    None
}

fn parse_mock_verb(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_VERB, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let Ok((total_opaque, body_rel)) = host.scan_opaque_until(
        HostOpaqueRule::VerbDelimiter { allow_star: true },
        RoleTag::BODY,
    ) else {
        host.close_node(m, None);
        return None;
    };
    let raw_body = host.slice_rel_str(body_rel).to_owned();
    let total = cmd_sp.cover(total_opaque);
    let mut items = Vec::with_capacity(raw_body.len());
    let mut off = body_rel.rel_start.saturating_sub(total.rel_start);
    for ch in raw_body.chars() {
        let len = ch.len_utf8() as u32;
        items.push(SemanticItem {
            rel_src_start: off,
            src_len: len,
            node: Arc::new(SemanticNode::new(
                len,
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font: FontChoice::Mono,
                    bold_mode: false,
                    in_text: true,
                    class: SemAtomClass::Ord,
                },
            )),
        });
        off += len;
    }
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: false,
        },
    ));
    host.close_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
}

fn parse_mock_def(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let is_global = site.trigger_idx == 1;
    let m = host.open_node(ID_DEF, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);

    host.skip_trivia();
    let Some(name_peek) = host.peek_atom(0) else {
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            "Missing control sequence after \\def",
            cmd_sp,
            cmd_sp.end(),
        );
        host.close_node(m, None);
        return None;
    };
    let target_cs = name_peek
        .text
        .strip_prefix('\\')
        .unwrap_or(name_peek.text)
        .to_owned();
    let name_sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::MacroDef);

    let mut arity = 0u8;
    let mut delimiters: Vec<Arc<str>> = Vec::new();
    let mut has_delimited_params = false;
    let mut delimiter_bloom = 0u64;

    while let Some(p) = host.peek_raw_atom(0) {
        if p.kind == LexAtomKind::OpenBrace {
            break;
        }
        if p.kind.is_trivia() {
            let _ = host.eat_raw_atom(RoleTag::TRIVIA, SemTokClass::Plain);
            continue;
        }
        if p.kind == LexAtomKind::HashMark {
            let _ = host.eat_raw_atom(RoleTag::ARG_1, SemTokClass::Parameter);
            if let Some(d_peek) = host.peek_raw_atom(0)
                && let Some(d_ch) = d_peek.text.chars().next()
                && d_ch.is_ascii_digit()
            {
                let _ = host.eat_raw_atom(RoleTag::ARG_1, SemTokClass::Parameter);
                arity = arity.saturating_add(1);
                delimiters.push(Arc::from(""));
            }
            continue;
        }
        let d_txt = p.text.to_owned();
        let _ = host.eat_raw_atom(RoleTag::SEP, SemTokClass::Delimiter);
        has_delimited_params = true;
        delimiter_bloom |= MacroShapeSummary::token_bloom_bit(&d_txt);
        if let Some(last_slot) = delimiters.last_mut() {
            *last_slot = if last_slot.is_empty() {
                Arc::from(d_txt.as_str())
            } else {
                Arc::from(format!("{last_slot}{d_txt}"))
            };
        }
    }

    let mut body_pieces: Vec<MacroBodyPiece> = Vec::new();
    let mut total_sp = cmd_sp.cover(name_sp);
    let mut brace_balance = 0i32;
    let mut mutates_env = false;

    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::OpenBrace)
    {
        let ob = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        total_sp = total_sp.cover(ob);
        let mut depth = 1u32;
        while let Some(p) = host.peek_raw_atom(0) {
            let kind = p.kind;
            let txt = p.text.to_owned();
            let frozen = p.frozen_elem;
            let alias = p.alias_sym;
            if kind == LexAtomKind::OpenBrace {
                depth += 1;
                brace_balance += 1;
            } else if kind == LexAtomKind::CloseBrace {
                depth -= 1;
                if depth == 0 {
                    let cb = host.eat_raw_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                    total_sp = total_sp.cover(cb);
                    break;
                }
                brace_balance -= 1;
            }
            let sp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Plain);
            total_sp = total_sp.cover(sp);
            if kind == LexAtomKind::HashMark
                && let Some(np) = host.peek_raw_atom(0)
                && let Some(d_ch) = np.text.chars().next()
                && ('1'..='9').contains(&d_ch)
            {
                let nsp = host.eat_raw_atom(RoleTag::BODY, SemTokClass::Parameter);
                total_sp = total_sp.cover(nsp);
                body_pieces.push(MacroBodyPiece::Param((d_ch as u8) - b'1'));
                continue;
            }
            if matches!(txt.as_str(), r"\def" | r"\gdef" | r"\let") {
                mutates_env = true;
            }
            body_pieces.push(MacroBodyPiece::Atom(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&txt),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            }));
        }
    }

    let sym = host.intern_symbol(&target_cs);
    let shape = MacroShapeSummary {
        unbalanced_closes: if brace_balance < 0 {
            vec![GroupOpenTag::Brace; (-brace_balance) as usize].into()
        } else {
            Arc::from([])
        },
        unbalanced_opens: if brace_balance > 0 {
            vec![GroupOpenTag::Brace; brace_balance as usize].into()
        } else {
            Arc::from([])
        },
        crossed_dyck: false,
        barriers: BarrierMask::NONE,
        arity,
        has_opt_arg: false,
        has_delimited_params,
        delimiter_bloom,
        mutates_env,
        mutates_container_state: false,
    };

    let body_arc: Arc<[MacroBodyPiece]> = body_pieces.into();
    let delims_opt = has_delimited_params.then(|| Arc::<[Arc<str>]>::from(delimiters));
    let mut h = ParseHasher128::new(0x4D4F_434B_4445_4631);
    h.write_u32(sym.0);
    h.write_u8(arity);
    h.write_u8(u8::from(has_delimited_params));
    let witness_hash128 =
        h.finish() ^ UserControlSeqDef::compute_witness(sym, false, None, arity, false, &body_arc);

    let def = UserControlSeqDef {
        name_sym: sym,
        def_id: None,
        is_undefined_tombstone: false,
        frozen_element: None,
        arity,
        opt_default: None,
        param_delimiters: delims_opt,
        body: body_arc,
        shape,
        witness_hash128,
    };
    host.define_symbol(BindingDecl {
        namespace: NamespaceId::CONTROL_SEQ,
        symbol: sym,
        value: BindingValue::ControlSeq(Arc::new(def)),
        name_span: name_sp,
        decl_span: total_sp,
        is_global,
        preview: Arc::from(format!("\\{target_cs}")),
    });
    host.close_node(m, None);
    None
}

fn parse_mock_let(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_LET, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.skip_trivia();
    let Some(lhs_p) = host.peek_atom(0) else {
        host.close_node(m, None);
        return None;
    };
    let lhs_cs = lhs_p
        .text
        .strip_prefix('\\')
        .unwrap_or(lhs_p.text)
        .to_owned();
    let lhs_sp = host.eat_atom(RoleTag::ARG_0, SemTokClass::MacroDef);

    host.skip_trivia();
    if host.peek_atom(0).is_some_and(|p| p.text == "=") {
        let _ = host.eat_atom(RoleTag::SEP, SemTokClass::Operator);
    }
    host.skip_trivia();
    let Some(rhs_p) = host.peek_atom(0) else {
        host.close_node(m, None);
        return None;
    };
    let rhs_txt = rhs_p.text.to_owned();
    let rhs_sp = host.eat_atom(RoleTag::ARG_1, SemTokClass::MacroCall);
    let total_sp = cmd_sp.cover(lhs_sp).cover(rhs_sp);

    let lhs_sym = host.intern_symbol(&lhs_cs);
    let rhs_cs = rhs_txt.strip_prefix('\\').unwrap_or(&rhs_txt);
    let rhs_sym = host.intern_symbol(rhs_cs);

    let existing = host.resolve_symbol(NamespaceId::CONTROL_SEQ, rhs_sym, rhs_sp);
    let new_def = if let Some(BindingValue::ControlSeq(u)) = existing.value {
        (*u).clone()
    } else if let Some((spec, _)) = MOCK_REGISTRY.resolve_control_seq(
        rhs_cs,
        LexMode::Math,
        &[PKG_BASE, PKG_EXT],
        PKG_BASE.bit(),
    ) {
        let body: Arc<[MacroBodyPiece]> = Arc::from([]);
        let witness =
            UserControlSeqDef::compute_witness(lhs_sym, false, Some(spec.id), 0, false, &body);
        UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: false,
            frozen_element: Some(spec.id),
            arity: 0,
            opt_default: None,
            param_delimiters: None,
            body,
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        }
    } else {
        let body: Arc<[MacroBodyPiece]> = Arc::from([]);
        let witness = UserControlSeqDef::compute_witness(lhs_sym, true, None, 0, false, &body);
        UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: true,
            frozen_element: None,
            arity: 0,
            opt_default: None,
            param_delimiters: None,
            body,
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        }
    };

    host.define_symbol(BindingDecl {
        namespace: NamespaceId::CONTROL_SEQ,
        symbol: lhs_sym,
        value: BindingValue::ControlSeq(Arc::new(new_def)),
        name_span: lhs_sp,
        decl_span: total_sp,
        is_global: false,
        preview: Arc::from(format!("\\let\\{lhs_cs}={rhs_txt}")),
    });
    host.close_node(m, None);
    None
}

async fn parse_mock_proof_cmd(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_PROOF_CMD, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    match site.trigger_idx {
        0 => {
            let arg = host.parse_math_field(&SCRIPT_SLOT[0], "\\Ax", None).await;
            host.group_state_mut::<MockProofState>().stack.push(arg);
            host.close_node(m, None);
            None
        }
        1 => {
            let concl = host.parse_math_field(&SCRIPT_SLOT[0], "\\Un", None).await;
            let premise = host
                .group_state_mut::<MockProofState>()
                .stack
                .pop()
                .unwrap_or_else(|| empty_base_item(cmd_sp.rel_start));
            let total = cmd_sp.cover(RelSpan::new(concl.rel_src_start, concl.src_len));
            let mut p = premise;
            p.rel_src_start = 0;
            let mut c = concl;
            c.rel_src_start = 0;
            let inf_node = Arc::new(SemanticNode::new(
                total.len,
                SemanticKind::Inference(Box::new(InferenceSpec {
                    premises: Arc::from([p]),
                    conclusion: c,
                    left: None,
                    right: None,
                    line: ProofLineSpec::Solid,
                    root_at_top: false,
                })),
            ));
            host.group_state_mut::<MockProofState>()
                .stack
                .push(SemanticItem {
                    rel_src_start: total.rel_start,
                    src_len: total.len,
                    node: inf_node,
                });
            host.close_node(m, None);
            None
        }
        _ => {
            let popped = host
                .group_state_mut::<MockProofState>()
                .stack
                .pop()
                .unwrap_or_else(|| empty_base_item(cmd_sp.rel_start));
            let node = Arc::clone(&popped.node);
            host.close_node(m, Some(&node));
            Some(SemanticItem {
                rel_src_start: cmd_sp.rel_start,
                src_len: cmd_sp.len,
                node,
            })
        }
    }
}

const fn default_doc(summary: &'static str) -> ElementDoc {
    ElementDoc {
        signature: "",
        summary,
    }
}

const PURE_ALG: ElementAlgebra = ElementAlgebra::PURE_ATOM;

static ELEM_BRACE: ElementSpec = ElementSpec {
    id: ID_BRACE_GROUP,
    debug_name: "brace_group",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('{')],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenBrace,
        body: BodyStructure::Sequence,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("Braced scope"),
    dispatch: stacked_element!(parse_mock_brace_group),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BEGINGROUP: ElementSpec = ElementSpec {
    id: ID_BEGINGROUP,
    debug_name: "begingroup",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("begingroup")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenBeginGroup,
        body: BodyStructure::Sequence,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\begingroup"),
    dispatch: stacked_element!(parse_mock_begingroup),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ENDGROUP: ElementSpec = ElementSpec {
    id: ID_ENDGROUP,
    debug_name: "endgroup",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("endgroup")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseEndGroup,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\endgroup"),
    dispatch: ElementDispatch::Sync(parse_misplaced_closer),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_FRAC: ElementSpec = ElementSpec {
    id: ID_FRAC,
    debug_name: "frac",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("frac")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: PURE_ALG,
    slots: FRAC_SLOTS,
    doc: default_doc("\\frac{num}{den}"),
    dispatch: stacked_element!(parse_mock_frac),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_SQRT: ElementSpec = ElementSpec {
    id: ID_SQRT,
    debug_name: "sqrt",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("sqrt")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..PURE_ALG
    },
    slots: SQRT_SLOTS,
    doc: default_doc("\\sqrt[deg]{body}"),
    dispatch: stacked_element!(parse_mock_sqrt),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_LEFT: ElementSpec = ElementSpec {
    id: ID_LEFT,
    debug_name: "left",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("left")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenLeft,
        body: BodyStructure::Sequence,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\left"),
    dispatch: stacked_element!(parse_mock_left_right),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_MIDDLE: ElementSpec = ElementSpec {
    id: ID_MIDDLE,
    debug_name: "middle",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("middle")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::MIDDLE,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\middle"),
    dispatch: ElementDispatch::Sync(parse_misplaced_closer),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_RIGHT: ElementSpec = ElementSpec {
    id: ID_RIGHT,
    debug_name: "right",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("right")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseRight,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\right"),
    dispatch: ElementDispatch::Sync(parse_misplaced_closer),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_OVER: ElementSpec = ElementSpec {
    id: ID_OVER,
    debug_name: "over",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("over")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: ElementAlgebra {
        barrier: BarrierMask::OVER_SPLIT,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\over"),
    dispatch: ElementDispatch::Sync(parse_mock_over),
    finalize_split: Some(default_finalize_split),
    lsp: ElementLspHooks::NONE,
};

static ELEM_CHOOSE: ElementSpec = ElementSpec {
    id: ID_CHOOSE,
    debug_name: "choose",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("choose")],
    active_modes: ModeMask::MATH,
    role: ElementRole::GroupSplit,
    algebra: ElementAlgebra {
        barrier: BarrierMask::OVER_SPLIT,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\choose"),
    dispatch: ElementDispatch::Sync(parse_mock_over),
    finalize_split: Some(default_finalize_split),
    lsp: ElementLspHooks::NONE,
};

static ELEM_STYLE_SWITCH: ElementSpec = ElementSpec {
    id: ID_STYLE_SWITCH,
    debug_name: "style_switch",
    package: PKG_BASE,
    triggers: &[
        TriggerPattern::ControlSeq("displaystyle"),
        TriggerPattern::ControlSeq("scriptstyle"),
        TriggerPattern::ControlSeq("nonscript"),
        TriggerPattern::ControlSeq("rm"),
        TriggerPattern::ControlSeq("large"),
    ],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::ScopeSwitch,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("Style switches"),
    dispatch: ElementDispatch::Sync(parse_mock_style_switch),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_COLOR_SWITCH: ElementSpec = ElementSpec {
    id: ID_COLOR_SWITCH,
    debug_name: "color",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("color")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::ScopeSwitch,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\color{name}"),
    dispatch: stacked_element!(parse_mock_color_switch),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_SUP_SUB: ElementSpec = ElementSpec {
    id: ID_SUP_SUB,
    debug_name: "sup_sub",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('^'), TriggerPattern::Char('_')],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: PURE_ALG,
    slots: SCRIPT_SLOT,
    doc: default_doc("^ / _"),
    dispatch: stacked_element!(parse_mock_sup_sub),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_PRIME: ElementSpec = ElementSpec {
    id: ID_PRIME,
    debug_name: "prime",
    package: PKG_BASE,
    triggers: &[TriggerPattern::Char('\'')],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: ElementAlgebra {
        peek_lookahead: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("'"),
    dispatch: ElementDispatch::Sync(parse_mock_prime),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_LIMITS: ElementSpec = ElementSpec {
    id: ID_LIMITS,
    debug_name: "limits",
    package: PKG_BASE,
    triggers: &[
        TriggerPattern::ControlSeq("limits"),
        TriggerPattern::ControlSeq("nolimits"),
    ],
    active_modes: ModeMask::MATH,
    role: ElementRole::NucleusModifier,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\limits / \\nolimits"),
    dispatch: ElementDispatch::Sync(parse_mock_limits),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_VERB: ElementSpec = ElementSpec {
    id: ID_VERB,
    debug_name: "verb",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("verb")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        opaque_lex: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\verb|...|"),
    dispatch: ElementDispatch::Sync(parse_mock_verb),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_DEF: ElementSpec = ElementSpec {
    id: ID_DEF,
    debug_name: "def",
    package: PKG_BASE,
    triggers: &[
        TriggerPattern::ControlSeq("def"),
        TriggerPattern::ControlSeq("gdef"),
    ],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\def / \\gdef"),
    dispatch: ElementDispatch::Sync(parse_mock_def),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_LET: ElementSpec = ElementSpec {
    id: ID_LET,
    debug_name: "let",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("let")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\let"),
    dispatch: ElementDispatch::Sync(parse_mock_let),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ALPHA: ElementSpec = ElementSpec {
    id: ID_ALPHA,
    debug_name: "alpha",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("alpha")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\alpha"),
    dispatch: ElementDispatch::FastSymbol {
        ch: '\u{03B1}',
        class: SemAtomClass::Ord,
        sym_kind: SymKind::GreekLower,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_SUM: ElementSpec = ElementSpec {
    id: ID_SUM,
    debug_name: "sum",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("sum")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\sum"),
    dispatch: ElementDispatch::FastLargeOp {
        large: Some('\u{2211}'),
        small: Some('\u{2211}'),
        limits: SemLimits::AutoDisp,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_PROOF_CMD: ElementSpec = ElementSpec {
    id: ID_PROOF_CMD,
    debug_name: "proof_cmd",
    package: PKG_BASE,
    triggers: &[
        TriggerPattern::ControlSeq("Ax"),
        TriggerPattern::ControlSeq("Un"),
        TriggerPattern::ControlSeq("Disp"),
    ],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_container_state: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("Mock bussproofs stack commands"),
    dispatch: stacked_element!(parse_mock_proof_cmd),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_EXT_BETA: ElementSpec = ElementSpec {
    id: ID_EXT_CMD,
    debug_name: "ext_beta",
    package: PKG_EXT,
    triggers: &[TriggerPattern::ControlSeq("extbeta")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("Autoloadable \\extbeta"),
    dispatch: ElementDispatch::FastSymbol {
        ch: '\u{03B2}',
        class: SemAtomClass::Ord,
        sym_kind: SymKind::GreekLower,
    },
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static BASE_ELEMENTS: &[&ElementSpec] = &[
    &ELEM_BRACE,
    &ELEM_BEGINGROUP,
    &ELEM_ENDGROUP,
    &ELEM_FRAC,
    &ELEM_SQRT,
    &ELEM_LEFT,
    &ELEM_MIDDLE,
    &ELEM_RIGHT,
    &ELEM_OVER,
    &ELEM_CHOOSE,
    &ELEM_STYLE_SWITCH,
    &ELEM_COLOR_SWITCH,
    &ELEM_SUP_SUB,
    &ELEM_PRIME,
    &ELEM_LIMITS,
    &ELEM_VERB,
    &ELEM_DEF,
    &ELEM_LET,
    &ELEM_ALPHA,
    &ELEM_SUM,
    &ELEM_PROOF_CMD,
];

static EXT_ELEMENTS: &[&ElementSpec] = &[&ELEM_EXT_BETA];

static MOCK_PACKAGES: &[PackageSpec] = &[
    PackageSpec {
        id: PKG_BASE,
        name: "base",
        default_priority: 5,
        dependencies: &[],
        elements: BASE_ELEMENTS,
    },
    PackageSpec {
        id: PKG_EXT,
        name: "ext",
        default_priority: 5,
        dependencies: &[],
        elements: EXT_ELEMENTS,
    },
];

static MOCK_REGISTRY: ElementRegistry = ElementRegistry::new(MOCK_PACKAGES);

fn mock_env() -> BindingEnv {
    BindingEnv::with_packages(1, &[(PKG_BASE, 5)], &[], PKG_EXT.bit())
}

// ============================================================================
// 5. `INV-2` Batch vs. Full Pre-Error Equivalence & `env_at_first_error`
// ============================================================================

#[test]
fn inv2_batch_vs_full_pre_error_equivalence_and_env_at_first_error_freeze() {
    let valid_cases = [
        r"\frac{\alpha + 1}{\sqrt[3]{x^2 + 1}}",
        r"{\displaystyle a \over b} + {\color{red} c \choose d}",
        r"\left(\color{red} a \middle| \scriptstyle b \right) + \sum\limits_0^n i",
        r"\verb|raw { % \frac| + x''_1^2",
        r"\def\ab{a + b} \ab^2",
    ];

    for src in valid_cases {
        let mut batch_env = mock_env();
        let batch_prog =
            parse_batch(src, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp).expect(src);
        let mut cache = ParseCache::new(256);
        let full = parse_full(
            src,
            &MOCK_REGISTRY,
            &mock_env(),
            &mut cache,
            MathLevel::Disp,
        );
        assert!(
            full.notices.is_empty(),
            "unexpected notices on {src}: {:?}",
            full.notices
        );
        assert_eq!(
            batch_prog.root, full.program.root,
            "Semantic IR mismatch on {src}"
        );
    }

    let err_src = r"\gdef\a{1} \undefinedone \gdef\b{2} \undefinedtwo";
    let mut batch_env = mock_env();
    let batch_err = parse_batch(err_src, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp)
        .expect_err("expected strict error");

    let mut cache = ParseCache::new(256);
    let full = parse_full(
        err_src,
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    let (first_strict, strict_offset) = full.first_strict_error().expect("expected strict notice");
    assert!(matches!(
        first_strict.source,
        NoticeSource::Strict { seq: 0, .. }
    ));
    assert_eq!(batch_err.0.0, first_strict.code);
    assert_eq!(batch_err.1, first_strict.reason);
    assert_eq!(batch_err.2, strict_offset);
    assert_eq!(full.notices.len(), 2);

    let frozen_env = full
        .env_at_first_error
        .as_ref()
        .expect("env_at_first_error frozen at seq == 0");
    let sym_a = frozen_env.lookup_symbol("a").expect("\\a interned");
    assert!(
        frozen_env
            .get_raw(NamespaceId::CONTROL_SEQ, sym_a)
            .is_some()
    );
    assert!(
        frozen_env
            .lookup_symbol("b")
            .and_then(|s| frozen_env.get_raw(NamespaceId::CONTROL_SEQ, s))
            .is_none(),
        "post-error \\gdef\\b must NOT leak into env_at_first_error!"
    );

    let sym_b_rec = full
        .env_after_recovered
        .lookup_symbol("b")
        .expect("\\b interned in recovered env");
    assert!(
        full.env_after_recovered
            .get_raw(NamespaceId::CONTROL_SEQ, sym_b_rec)
            .is_some()
    );
}

// ============================================================================
// 6. Two-Tier TeX / `etex.ch` `[48.1191]` `\middle` & `\over` Scoping + `compose`
// ============================================================================

#[test]
fn two_tier_tex_and_etex_middle_scoping_verified_through_compose() {
    let mut cache = ParseCache::new(256);
    let env = mock_env();
    let font = crate::bundled_font();

    let f_color = parse_full(
        r"\left(\color{red} a \middle| b \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_color.notices.is_empty());
    let mut comp_cache = ComposeCache::new();
    let (frame_color, _, _) = compose_root(
        &f_color.program.root,
        &font,
        MathLevel::Disp,
        &mut comp_cache,
    );

    fn collect_subframes(f: &Frame) -> Vec<(u32, u32, PaintToken, &Frame)> {
        f.items
            .iter()
            .filter_map(|ci: &ChildItem| match &ci.content {
                IrElement::SubFrame(sf) => {
                    Some((ci.rel_src_start, ci.src_len, sf.ink, sf.as_ref()))
                }
                _ => None,
            })
            .collect()
    }
    fn has_ink_anywhere(f: &Frame, target: PaintToken) -> bool {
        if f.ink == target {
            return true;
        }
        for ci in f.items.iter() {
            match &ci.content {
                IrElement::CharAtom { ink, .. }
                | IrElement::RuleBar { ink, .. }
                | IrElement::SlantStroke { ink, .. }
                | IrElement::Contour { ink, .. } => {
                    if *ink == target {
                        return true;
                    }
                }
                IrElement::SubFrame(sf) => {
                    if has_ink_anywhere(sf, target) {
                        return true;
                    }
                }
                IrElement::CaretStop { .. } => {}
            }
        }
        false
    }

    let root_kids = collect_subframes(&frame_color);
    assert_eq!(root_kids.len(), 1);
    let delim_children = collect_subframes(root_kids[0].3);
    assert_eq!(delim_children.len(), 5);
    assert!(
        !has_ink_anywhere(delim_children[0].3, RED_PAINT),
        "\\left( must be uncolored"
    );
    assert!(
        has_ink_anywhere(delim_children[1].3, RED_PAINT),
        "segment 0 `a` must be RED"
    );
    assert!(
        has_ink_anywhere(delim_children[2].3, RED_PAINT),
        "\\middle| must be RED (pre-unsave)"
    );
    assert!(
        !has_ink_anywhere(delim_children[3].3, RED_PAINT),
        "segment 1 `b` must reset to uncolored after unsave!"
    );
    assert!(
        !has_ink_anywhere(delim_children[4].3, RED_PAINT),
        "\\right) must reset to uncolored after unsave!"
    );

    // 2. `\left(\rm a \middle| b \right)`: `a` Roman upright, `b` DefaultMath italic!
    let f_rm = parse_full(
        r"\left(\rm a \middle| b \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let SemanticKind::Row { items: rm_top, .. } = &f_rm.program.root.kind else {
        panic!("expected root Row");
    };
    let SemanticKind::DelimGroup {
        segments: rm_segs, ..
    } = &rm_top[0].node.kind
    else {
        panic!("expected DelimGroup");
    };
    let SemanticKind::Row { items: s0, .. } = &rm_segs[0].node.kind else {
        panic!("expected seg0 Row");
    };
    let SemanticKind::Row { items: s1, .. } = &rm_segs[1].node.kind else {
        panic!("expected seg1 Row");
    };
    assert!(matches!(
        s0[0].node.kind,
        SemanticKind::Sym {
            raw_ch: 'a',
            styled_ch: 'a',
            font: FontChoice::Roman,
            ..
        }
    ));
    assert!(matches!(
        s1[0].node.kind,
        SemanticKind::Sym {
            raw_ch: 'b',
            styled_ch: '\u{1D44F}',
            font: FontChoice::DefaultMath,
            ..
        }
    ));

    // 3. `\left(\scriptstyle a \middle| b \right)`: `\scriptstyle` persists across `\middle` onto `b`!
    let f_script = parse_full(
        r"\left(\scriptstyle a \middle| b \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let (frame_script, _, _) = compose_root(
        &f_script.program.root,
        &font,
        MathLevel::Disp,
        &mut comp_cache,
    );
    let sc_kids = collect_subframes(collect_subframes(&frame_script)[0].3);
    let f_disp_b = parse_full("b", &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let (frame_disp_b, _, _) = compose_root(
        &f_disp_b.program.root,
        &font,
        MathLevel::Disp,
        &mut comp_cache,
    );
    assert!(
        sc_kids[3].3.bounds.ascent < frame_disp_b.bounds.ascent,
        "`b` after `\\middle|` must remain in persisted `\\scriptstyle` (`{}` < `{}`)",
        sc_kids[3].3.bounds.ascent,
        frame_disp_b.bounds.ascent
    );

    // 4. `{\color{red} a \over b}` and `a \over b \over c`:
    let f_over_color = parse_full(
        r"{\color{red} a \over b}",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let (frame_over_c, _, _) = compose_root(
        &f_over_color.program.root,
        &font,
        MathLevel::Disp,
        &mut comp_cache,
    );
    assert!(has_ink_anywhere(&frame_over_c, RED_PAINT));

    let f_ambig = parse_full(
        r"a \over b \over c",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f_ambig.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::AMBIGUOUS_USE_OF.0)
    );
}

// ============================================================================
// 7. Nucleus Modifiers, Prime Coalescing & `\limits` Rules
// ============================================================================

#[test]
fn nucleus_modifiers_prime_coalescing_and_limits_rules() {
    let mut cache = ParseCache::new(256);
    let env = mock_env();

    for ok_src in [r"x'^2", r"x''_1^2", r"x\rm^2", r"\sum\limits_0^n"] {
        let parsed = parse_full(ok_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        assert!(
            parsed.notices.is_empty(),
            "expected `{ok_src}` to succeed without notices, got {:?}",
            parsed.notices
        );
    }

    let err_cases: &[(&str, ErrorId)] = &[
        (r"x'\rm^2", ErrorId::DOUBLE_EXPONENT),
        (r"x^2'", ErrorId::DOUBLE_EXPONENT_PRIME),
        (r"x^a^b", ErrorId::DOUBLE_EXPONENT),
        (r"x_a_b", ErrorId::DOUBLE_SUBSCRIPTS),
        (r"x\limits^2", ErrorId::MISPLACED_LIMITS),
    ];
    for &(src, expected_id) in err_cases {
        let parsed = parse_full(src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        assert_eq!(
            parsed.first_strict_error().map(|(n, _)| n.code),
            Some(expected_id.0),
            "expected `{src}` to emit `{}`",
            expected_id.0
        );
    }
}

// ============================================================================
// 8. 4-Tier Symbol Resolution (`\let` Frozen Builtin, Delimited `\def`, Autoload)
// ============================================================================

#[test]
fn four_tier_symbol_resolution_frozen_let_delimited_def_and_autoload() {
    let mut cache = ParseCache::new(256);
    let env = mock_env();

    let f_ab = parse_full(
        r"\def\ab{a + b} \ab^2",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_ab.notices.is_empty());
    let SemanticKind::Row { items, .. } = &f_ab.program.root.kind else {
        panic!("expected root Row");
    };
    assert_eq!(items.len(), 3);
    assert!(matches!(items[2].node.kind, SemanticKind::Scripts { .. }));

    let f_let = parse_full(
        r"\let\myfrac=\frac \def\frac{0} \myfrac{1}{2} + \frac",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_let.notices.is_empty());
    let SemanticKind::Row {
        items: let_items, ..
    } = &f_let.program.root.kind
    else {
        panic!("expected root Row");
    };
    assert!(matches!(let_items[0].node.kind, SemanticKind::Frac { .. }));
    assert!(matches!(
        let_items[2].node.kind,
        SemanticKind::Sym { raw_ch: '0', .. }
    ));

    let f_dead = parse_full(
        r"\let\frac=\undefined \frac",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f_dead.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::UNDEFINED_CONTROL_SEQ.0)
    );

    let f_delim = parse_full(
        r"\def\stop{BAD} \def\pick#1\stop{(#1)} \pick x+z\stop",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_delim.notices.is_empty());
    assert_eq!(f_delim.symbols.defs.len(), 2);
    assert!(!f_delim.symbols.expansions.is_empty());

    let f_auto = parse_full(
        r"x + \extbeta",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_auto.notices.is_empty());
    assert!(f_auto.env_after_recovered.active_pkgs().contains(PKG_EXT));
}

// ============================================================================
// 9. Sublinear Incremental Reparse Bit-for-Bit Equivalence & Cache Reuse
// ============================================================================

fn assert_edit_matches_cold(
    prev: &crate::parse::ParsedFormula,
    model: &mut String,
    del: std::ops::Range<usize>,
    ins: &str,
    env: &BindingEnv,
    cache: &mut ParseCache,
) -> crate::parse::ParsedFormula {
    let inc = edit_parsed_formula(
        prev,
        (del.start as u32)..(del.end as u32),
        ins,
        &MOCK_REGISTRY,
        env,
        cache,
        MathLevel::Disp,
    );
    model.replace_range(del, ins);

    let mut cold_cache = ParseCache::new(512);
    let cold = parse_full(model, &MOCK_REGISTRY, env, &mut cold_cache, MathLevel::Disp);

    assert_eq!(
        inc.rope.slice_to_cow(0..inc.rope.byte_len()),
        model.as_str()
    );
    assert_eq!(
        inc.program.root, cold.program.root,
        "incremental vs cold Semantic IR diverged on `{model}`"
    );
    assert_eq!(
        inc.notices.len(),
        cold.notices.len(),
        "incremental vs cold notices diverged on `{model}`: inc={:?} vs cold={:?}",
        inc.notices,
        cold.notices
    );
    for (na, nb) in inc.notices.iter().zip(cold.notices.iter()) {
        assert_eq!(na.code, nb.code);
        assert_eq!(na.span, nb.span);
        assert_eq!(na.source, nb.source);
    }
    inc
}

#[test]
fn incremental_reparse_bit_for_bit_equivalence_and_cache_reuse() {
    let env = mock_env();
    let mut cache = ParseCache::new(1024);

    let mut src: String = (0..120)
        .map(|i| format!("x_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut cur = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(cur.syntax_root.chunks.height() >= 1);

    let mid_pos = src.find("x_{60}").unwrap();
    cur = assert_edit_matches_cold(
        &cur,
        &mut src,
        mid_pos..(mid_pos + "x_{60}".len()),
        r"\frac{\alpha}{2}",
        &env,
        &mut cache,
    );
    assert!(
        cur.stats.cst_reused > 100,
        "expected sublinear chunk reuse on middle edit, got {:?}",
        cur.stats
    );

    cur = assert_edit_matches_cold(&cur, &mut src, 0..0, "z_0 + ", &env, &mut cache);
    assert!(cur.stats.cst_reused > 100);

    let end0 = src.len();
    cur = assert_edit_matches_cold(&cur, &mut src, end0..end0, r" + \frac{a", &env, &mut cache);
    assert_eq!(cur.notices.len(), 2);
    assert_eq!(
        cur.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::EXTRA_OPEN_MISSING_CLOSE.0)
    );
    assert_eq!(cur.notices[1].code, ErrorId::MISSING_ARG_FOR.0);
    let end1 = src.len();
    cur = assert_edit_matches_cold(&cur, &mut src, end1..end1, "}{b}", &env, &mut cache);
    assert!(cur.notices.is_empty());

    let alpha_pos = src.find(r"\alpha").unwrap();
    let cursor = RedCursor::locate(&cur.syntax_root, alpha_pos as u32);
    assert!(cursor.ancestors.len() >= 2);
    let _ = assert_edit_matches_cold(
        &cur,
        &mut src,
        alpha_pos..(alpha_pos + r"\alpha".len()),
        r"\alpha + 1",
        &env,
        &mut cache,
    );

    // 2. `\verb|{|` opaque edit (`OPAQUE_LEX` protection):
    let mut verb_src = r"a + \verb|{unbalanced| + b".to_owned();
    let mut verb_f = parse_full(&verb_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let b_pos = verb_src.rfind('b').unwrap();
    verb_f = assert_edit_matches_cold(
        &verb_f,
        &mut verb_src,
        b_pos..(b_pos + 1),
        "c^2",
        &env,
        &mut cache,
    );
    let v_pos = verb_src.find("{unbalanced").unwrap();
    let _ = assert_edit_matches_cold(
        &verb_f,
        &mut verb_src,
        v_pos..(v_pos + "{unbalanced".len()),
        "}still_raw%",
        &env,
        &mut cache,
    );

    // 3. `\gdef` `ChunkEnvDelta` replay across cached chunks:
    let filler = (0..50)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut gdef_src = format!(r"\gdef\k{{\alpha}} + {filler} + \k");
    let gdef_f = parse_full(&gdef_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(gdef_f.notices.is_empty());
    let k_tail = gdef_src.rfind(r"\k").unwrap();
    let gdef_len = gdef_src.len();
    let gdef_after = assert_edit_matches_cold(
        &gdef_f,
        &mut gdef_src,
        k_tail..gdef_len,
        r"\k^2 + 1",
        &env,
        &mut cache,
    );
    assert!(gdef_after.notices.is_empty());

    // 4. `HAS_CONTAINER_STATE` (`MockProofState`) unbraced multi-chunk vs closed `{ \Ax{p} \Un{q} \Disp }`:
    let mut proof_src = format!(r"\Ax{{p}} {filler} + \Un{{q}} \Disp");
    let proof_f = parse_full(
        &proof_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(proof_f.notices.is_empty());
    let a10_pos = proof_src.find("a_{10}").unwrap();
    let _ = assert_edit_matches_cold(
        &proof_f,
        &mut proof_src,
        a10_pos..(a10_pos + "a_{10}".len()),
        "a_{100}",
        &env,
        &mut cache,
    );

    let closed_proof_src = format!(r"{{\Ax{{p}} \Un{{q}} \Disp}} + {filler}");
    let closed_proof_f = parse_full(
        &closed_proof_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        !closed_proof_f
            .syntax_root
            .flags
            .contains(NodeFlags::HAS_CONTAINER_STATE),
        "closed brace container must clear outer HAS_CONTAINER_STATE after draining GroupFrame!"
    );
}

// ============================================================================
// 10. Deep Nested Groups on `2 MiB` Stack (`src/stack.rs` `Calls` + Budget Guard)
// ============================================================================

#[test]
fn deep_nested_braces_run_in_constant_machine_stack_and_enforce_nesting_budget() {
    let handle = std::thread::Builder::new()
        .name("parse-nesting-2mib".to_owned())
        .stack_size(2 << 20)
        .spawn(|| {
            // 350 nested `\begingroup ... \endgroup` or `{...}` via `ELEM_BEGINGROUP` / `parse_math_field`:
            // Notice: `\frac{\frac{...}{1}}{1}` nests `2` levels per `\frac`, so 300 nested `{...}` via `\frac`
            // (`logical_depth <= 800 = MAX_NESTING`) runs in O(1) machine stack on 2 MiB thread!
            let mut ok_nested = "x".to_owned();
            for _ in 0..300 {
                ok_nested = format!(r"\frac{{{ok_nested}}}{{1}}");
            }
            let mut cache = ParseCache::new(64);
            let parsed_ok = parse_full(
                &ok_nested,
                &MOCK_REGISTRY,
                &mock_env(),
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                parsed_ok.notices.is_empty(),
                "expected 300-deep \\frac to succeed on 2 MiB stack, got {:?}",
                parsed_ok.notices
            );

            // 500 nested `\frac{...}{1}` (`logical_depth = 1000 > 800 = MAX_NESTING`) triggers `FormulaNestedTooDeep`:
            let mut too_deep = "x".to_owned();
            for _ in 0..500 {
                too_deep = format!(r"\frac{{{too_deep}}}{{1}}");
            }
            let parsed_deep = parse_full(
                &too_deep,
                &MOCK_REGISTRY,
                &mock_env(),
                &mut cache,
                MathLevel::Disp,
            );
            assert_eq!(
                parsed_deep.first_strict_error().map(|(n, _)| n.code),
                Some(ErrorId::NESTING_TOO_DEEP.0)
            );
        })
        .expect("spawn 2 MiB stack thread");

    handle.join().expect("deep nesting test passed");
}
