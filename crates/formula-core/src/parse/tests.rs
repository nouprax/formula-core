//! Comprehensive Phase-1 Kernel Unit, Algebraic-Law, Mock Mini-Grammar, Incremental,
//! and 200,000-Level `2 MiB`-Stack Stress Tests (`docs/parse-lsp-architecture.md`).

use std::sync::Arc;

use crate::compose::{ComposeCache, compose_root};
use crate::ir::{Frame, IrElement, ONE_EM, PaintToken};
use crate::parse::element::{
    BRACE_DELIMITER_DIAG, BarrierMask, BodyStructure, DyckContribution, ElementAlgebra,
    ElementDispatch, ElementDoc, ElementId, ElementLspHooks, ElementRegistry, ElementRole,
    ElementSpec, GroupSplitRecord, LexMode, ModeMask, PackageSpec, PkgId, RoleTag, SemTokClass,
    SlotKind, SlotSpec, StyleMutation, TriggerPattern, TriggerSite, stacked_element,
    tex_fraction_split_finalizer,
};
use crate::parse::host::{
    AtomEntry, BindingDecl, DelimiterDiagnostics, Host, HostOpaqueRule, ScopeStyle, StopCond,
    StopOutcome,
};
use crate::parse::notice::{CodeUnit, ErrorId, NoticeSource, RelSpan};
use crate::parse::symbol::{GroupOpenTag, MacroShapeSummary, NamespaceId, SymbolId};
use crate::parse::tree::{
    BinTransducer, ChunkPayload, LoweredProgram, NodeFlags, NonScriptXfer, RedCursor,
    RowBoundarySummary, SyntaxChild, SyntaxChunk, SyntaxNode, SyntaxToken,
};
use crate::parse::{
    BindingEnv, BindingValue, CompactAtomText, LexAtomKind, MacroBodyPiece, ParseCache, TextRope,
    UserControlSeqDef, VirtualAtom, edit_parsed_formula, parse_full,
};
use crate::semantic::{
    ColPlacement, FontChoice, InferenceSpec, MathLevel, ProofLineSpec, SemAtomClass, SemLimits,
    SemanticItem, SemanticKind, SemanticNode,
};
use crate::symbols::Kind as SymKind;

fn parse_strict_via_full(
    latex: &str,
    registry: &ElementRegistry,
    env: &mut BindingEnv,
    math_level: MathLevel,
) -> Result<LoweredProgram, (ErrorId, String, u32)> {
    let mut cache = ParseCache::new(1);
    let full = parse_full(latex, registry, env, &mut cache, math_level);
    assert_eq!(full.rope.byte_len(), full.syntax_root.byte_len);
    let first_err = full
        .first_strict_error()
        .map(|(notice, strict_off)| (ErrorId(notice.code), notice.reason.to_string(), strict_off));
    if let Some(err) = first_err {
        let mut strict_env = full.env_at_first_error.unwrap_or(full.env_after_recovered);
        strict_env.unwind_formula_groups();
        *env = strict_env;
        Err(err)
    } else {
        *env = full.env_after_recovered;
        Ok(full.program)
    }
}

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

fn oracle_lsp_byte_to_line_col(s: &str, byte_off: usize, unit: CodeUnit) -> (u32, u32) {
    let bytes = s.as_bytes();
    let mut line = 0u32;
    let mut line_start = 0usize;
    let mut idx = 0usize;
    while idx < byte_off {
        if bytes[idx] == b'\r' {
            line += 1;
            if idx + 1 < bytes.len() && bytes[idx + 1] == b'\n' {
                idx += 2;
                line_start = idx;
                continue;
            }
            idx += 1;
            line_start = idx;
            continue;
        }
        if bytes[idx] == b'\n' {
            line += 1;
            idx += 1;
            line_start = idx;
            continue;
        }
        idx += 1;
    }
    let col_slice = &s[line_start..byte_off];
    let col = match unit {
        CodeUnit::Utf8 => col_slice.len() as u32,
        CodeUnit::Utf16 => col_slice.encode_utf16().count() as u32,
        CodeUnit::Utf32 => col_slice.chars().count() as u32,
    };
    (line, col)
}

#[test]
fn text_rope_4_metric_edits_and_bidirectional_code_unit_positions() {
    let line_template =
        "f(𝑥) = α + ∑_{i=0}^{n} 𝔸_i % 中🧪\nsecond_line\r\nthird(β, ∫)\rfourth_cr_only\n";
    let full_text = line_template.repeat(180);
    let mut rope = TextRope::from_str_slice(&full_text);

    assert_eq!(rope.byte_len() as usize, full_text.len());
    assert!(
        rope.chunks_in_range(0..rope.byte_len()).count() >= 4,
        "expected multi-leaf B-tree rope"
    );
    assert_eq!(rope.slice_to_cow(0..rope.byte_len()), full_text);

    let char_offsets: Vec<usize> = full_text
        .char_indices()
        .map(|(i, _)| i)
        .step_by(11)
        .chain(std::iter::once(full_text.len()))
        .collect();

    for &off in &char_offsets {
        // Skip byte offset landing strictly inside a `\r\n` pair for `line_col_to_byte` round-trip
        // (mid-CRLF byte offset maps to start of the next line before `\n`, whereas `line_col_to_byte`
        // canonically resolves `(line + 1, 0)` after the full `\r\n` terminator).
        let mid_crlf = off > 0
            && off < full_text.len()
            && full_text.as_bytes()[off - 1] == b'\r'
            && full_text.as_bytes()[off] == b'\n';
        if mid_crlf {
            continue;
        }
        for unit in [CodeUnit::Utf8, CodeUnit::Utf16, CodeUnit::Utf32] {
            let expected = oracle_lsp_byte_to_line_col(&full_text, off, unit);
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
        (2100, 2100, "\r% standalone CR comment 中\r\n"),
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

    let samples = [
        DyckSummary::neutral(),
        DyckSummary::open(GroupOpenTag::Brace),
        DyckSummary::close(GroupOpenTag::Brace),
        DyckSummary::open(GroupOpenTag::Custom(1)),
        DyckSummary::close(GroupOpenTag::Custom(1)),
        DyckSummary::open(GroupOpenTag::Custom(2)),
        DyckSummary::close(GroupOpenTag::Custom(2)),
        DyckSummary::open(GroupOpenTag::Named(3, SymbolId(1))),
        DyckSummary::close(GroupOpenTag::Named(3, SymbolId(1))),
        DyckSummary::close(GroupOpenTag::Named(3, SymbolId(2))),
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

const DYCK_LEFT_RIGHT: u16 = 1;
const DYCK_ENV: u16 = 2;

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
const ID_FAST_RM: ElementId = ElementId(38);
const ID_BETA: ElementId = ElementId(39);
const ID_BEGINGROUP_CTRL: ElementId = ElementId(40);
const ID_BEGIN_ENV: ElementId = ElementId(41);
const ID_END_ENV: ElementId = ElementId(42);
const ID_ROW_BRK: ElementId = ElementId(43);

fn on_missing_left_right(host: &mut Host<'_, '_>, _expected: GroupOpenTag, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::EXTRA_LEFT_MISSING_RIGHT,
        "Extra \\left or missing \\right",
        span,
        span.end(),
    );
}

const LEFT_RIGHT_DELIMITER_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_missing_left_right,
    on_stray_close_brace: on_missing_left_right,
    on_named_mismatch: None,
};

fn on_missing_env_end(host: &mut Host<'_, '_>, expected: GroupOpenTag, span: RelSpan) {
    let name = match expected {
        GroupOpenTag::Named(_, sym) => host.resolve_symbol_arc(sym),
        _ => Arc::from(""),
    };
    host.emit_strict_error(
        ErrorId::ENV_MISSING_END,
        format!("Missing \\end{{{name}}}"),
        span,
        span.end(),
    );
}

fn on_stray_brace_in_env(host: &mut Host<'_, '_>, _expected: GroupOpenTag, span: RelSpan) {
    host.emit_strict_error(
        ErrorId::MISSING_BEGIN_EXTRA_END,
        "Extra close brace or missing open brace",
        span,
        span.end(),
    );
}

fn on_env_name_mismatch(
    host: &mut Host<'_, '_>,
    expected_sym: SymbolId,
    actual_trimmed: &str,
    span: RelSpan,
) {
    let exp_str = host.resolve_symbol_arc(expected_sym);
    host.emit_strict_error(
        ErrorId::ENV_BAD_END,
        format!("\\begin{{{exp_str}}} ended with \\end{{{actual_trimmed}}}"),
        span,
        span.end(),
    );
}

const ENV_DELIMITER_DIAG: DelimiterDiagnostics = DelimiterDiagnostics {
    on_missing_closer: on_missing_env_end,
    on_stray_close_brace: on_stray_brace_in_env,
    on_named_mismatch: Some(on_env_name_mismatch),
};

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
            StopCond::ClosingTag {
                tag: GroupOpenTag::Brace,
                diag: BRACE_DELIMITER_DIAG,
            },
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

fn parse_mock_begingroup(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_BEGINGROUP, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    host.push_begingroup();
    host.close_node(m, None);
    None
}

fn parse_mock_endgroup(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_ENDGROUP, RoleTag::ROOT, LexMode::Math);
    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    if !host.pop_endgroup() {
        host.emit_strict_error(
            ErrorId::MISSING_BEGINGROUP,
            "Missing \\begingroup or extra \\endgroup",
            sp,
            sp.end(),
        );
    }
    host.close_node(m, None);
    None
}

fn parse_mock_begingroup_ctrl(host: &mut Host<'_, '_>, site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_BEGINGROUP_CTRL, RoleTag::ROOT, LexMode::Math);
    let _ = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    if site.trigger_idx == 0 {
        host.begingroup_reset();
    } else {
        host.begingroup_sandbox();
    }
    host.close_node(m, None);
    None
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
    } else if site.elem_id == ID_ROW_BRK {
        (ErrorId::MISPLACED, "Misplaced \\\\")
    } else {
        (
            ErrorId::MISSING_BEGIN_EXTRA_END,
            "Missing \\begin or extra \\end",
        )
    };
    host.emit_strict_error(err_id, msg, sp, sp.end());
    host.close_node(m, None);
    None
}

async fn parse_mock_begin_env(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_isolating_node(ID_BEGIN_ENV, RoleTag::ROOT, LexMode::Math);
    let begin_sp = host.eat_atom(RoleTag::OPEN, SemTokClass::BuiltinCommand);
    host.skip_trivia();
    let mut open_total = begin_sp;
    let mut env_name = String::new();
    if host
        .peek_atom(0)
        .is_some_and(|p| p.kind == LexAtomKind::OpenBrace)
    {
        let ob = host.eat_atom(RoleTag::OPEN, SemTokClass::Delimiter);
        open_total = open_total.cover(ob);
        while let Some(p) = host.peek_raw_atom(0) {
            if p.kind == LexAtomKind::CloseBrace {
                let cb = host.eat_atom(RoleTag::CLOSE, SemTokClass::Delimiter);
                open_total = open_total.cover(cb);
                break;
            }
            env_name.push_str(p.text);
            let sp = host.eat_raw_atom(RoleTag::ARG_0, SemTokClass::Environment);
            open_total = open_total.cover(sp);
        }
    } else {
        host.emit_strict_error(
            ErrorId::MISSING_ARG_FOR,
            "Missing environment name for \\begin",
            begin_sp,
            begin_sp.end(),
        );
        host.close_container_node(m, None);
        return None;
    }

    let trimmed = env_name.trim().to_owned();
    let env_sym = host.intern_symbol(&trimmed);
    host.record_dyck(super::core::DyckSummary::open(GroupOpenTag::Named(
        DYCK_ENV, env_sym,
    )));

    let entry_st = host.active_style();
    let mut all_cells: Vec<SemanticItem> = Vec::new();
    let mut cur_start = open_total.end();
    let close_end;

    loop {
        let prev_mode = host.enter_scoped_group(entry_st, LexMode::Math, true, true);
        let out = host
            .continue_group_until(StopCond::ClosingOrBarrier {
                closing: Some((GroupOpenTag::Named(DYCK_ENV, env_sym), ENV_DELIMITER_DIAG)),
                barriers: BarrierMask::CELL_AMP.union(BarrierMask::ROW_BRK),
            })
            .await;
        let cell_items = host.exit_scoped_group(prev_mode, true);
        match out {
            StopOutcome::Barrier { span: sep_sp, .. } => {
                all_cells.push(wrap_segment_row(cell_items, cur_start, sep_sp.rel_start));
                cur_start = sep_sp.end();
            }
            StopOutcome::Closed(end_sp) => {
                all_cells.push(wrap_segment_row(cell_items, cur_start, end_sp.rel_start));
                close_end = end_sp.end();
                break;
            }
            StopOutcome::UnclosedRecovered { at_rel, .. } => {
                all_cells.push(wrap_segment_row(cell_items, cur_start, at_rel));
                close_end = at_rel;
                break;
            }
            StopOutcome::Eof => {
                let end_at = cell_items
                    .last()
                    .map_or(cur_start, |l| l.rel_src_start + l.src_len);
                all_cells.push(wrap_segment_row(cell_items, cur_start, end_at));
                close_end = end_at;
                break;
            }
        }
    }

    let total = RelSpan::new(
        open_total.rel_start,
        close_end.saturating_sub(open_total.rel_start),
    );
    for c in &mut all_cells {
        c.rel_src_start = c.rel_src_start.saturating_sub(total.rel_start);
    }
    let node = Arc::new(SemanticNode::new(
        total.len,
        SemanticKind::Row {
            items: all_cells.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    host.close_container_node(m, Some(&node));
    Some(SemanticItem {
        rel_src_start: total.rel_start,
        src_len: total.len,
        node,
    })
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
        let off = host.scope_base();
        let _ = off;
        let sp = RelSpan::new(0, 0);
        host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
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
        super::core::DyckSummary::open(GroupOpenTag::Custom(DYCK_LEFT_RIGHT)),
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
                closing: Some((
                    GroupOpenTag::Custom(DYCK_LEFT_RIGHT),
                    LEFT_RIGHT_DELIMITER_DIAG,
                )),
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
        finalize: tex_fraction_split_finalizer,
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
        _ => StyleMutation::SizeScale((ONE_EM * 6) / 5),
    };
    host.push_style_switch(mutation, sp);
    host.close_node(m, None);
    None
}

fn parse_mock_color_switch(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ID_COLOR_SWITCH, RoleTag::ROOT, LexMode::Math);
    let cmd_sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
    let Ok(opaque) = host.scan_opaque_until(HostOpaqueRule::BracedRawArg, RoleTag::ARG_0) else {
        host.close_node(m, None);
        return None;
    };
    let paint = match opaque.as_str(host).trim() {
        "red" => RED_PAINT,
        "blue" => BLUE_PAINT,
        _ => PaintToken::Inherit,
    };
    host.push_style_switch(StyleMutation::Ink(paint), cmd_sp.cover(opaque.total_span));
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
    let Ok(opaque) = host.scan_opaque_until(
        HostOpaqueRule::VerbDelimiter { allow_star: true },
        RoleTag::BODY,
    ) else {
        host.close_node(m, None);
        return None;
    };
    let raw_body = opaque.as_str(host).to_owned();
    let total = cmd_sp.cover(opaque.total_span);
    let mut items = Vec::with_capacity(raw_body.len());
    let mut byte_off = 0u32;
    for ch in raw_body.chars() {
        let len = ch.len_utf8() as u32;
        let ch_sp = opaque.map_body_subspan(byte_off, len);
        items.push(SemanticItem {
            rel_src_start: ch_sp.rel_start.saturating_sub(total.rel_start),
            src_len: ch_sp.len,
            node: Arc::new(SemanticNode::new(
                ch_sp.len,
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
        byte_off += len;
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
        host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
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
    let mut mutates_container_state = false;
    let mut crossed_dyck = false;
    let mut barriers = BarrierMask::NONE;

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
            match txt.as_str() {
                r"\def" | r"\gdef" | r"\let" | r"\extbeta" => {
                    mutates_env = true;
                }
                r"\begingroup" | r"\endgroup" | r"\begingroupReset" | r"\begingroupSandbox" => {
                    mutates_env = true;
                    mutates_container_state = true;
                }
                r"\Ax" | r"\Un" | r"\Disp" | r"\rm" | r"\large" | r"\color" | r"\displaystyle"
                | r"\scriptstyle" | r"\nonscript" => {
                    mutates_container_state = true;
                }
                r"\over" | r"\choose" => {
                    barriers = barriers.union(BarrierMask::OVER_SPLIT);
                }
                r"\\" => {
                    barriers = barriers.union(BarrierMask::ROW_BRK);
                }
                "&" => {
                    barriers = barriers.union(BarrierMask::CELL_AMP);
                }
                r"\middle" => {
                    barriers = barriers.union(BarrierMask::MIDDLE);
                }
                r"\left" | r"\right" | r"\begin" | r"\end" | r"\verb" => {
                    crossed_dyck = true;
                }
                _ => {}
            }
            body_pieces.push(MacroBodyPiece::Atom(VirtualAtom {
                kind,
                text: CompactAtomText::from_str_slice(&txt),
                origin_span: sp,
                frozen_elem: frozen,
                alias_sym: alias,
            }));
        }
        if depth > 0 {
            host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
        }
    } else {
        host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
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
        crossed_dyck,
        barriers,
        arity,
        has_opt_arg: false,
        has_delimited_params,
        delimiter_bloom,
        mutates_env,
        mutates_container_state,
    };

    let body_arc: Arc<[MacroBodyPiece]> = body_pieces.into();
    let delims_opt = has_delimited_params.then(|| Arc::<[Arc<str>]>::from(delimiters));
    let witness_hash128 = UserControlSeqDef::compute_witness(
        &target_cs,
        false,
        None,
        arity,
        None,
        delims_opt.as_deref(),
        &body_arc,
    );

    let def = UserControlSeqDef {
        name_sym: sym,
        def_id: None,
        is_undefined_tombstone: false,
        is_unexpandable_token: false,
        frozen_element: None,
        arity,
        opt_default: None,
        leading_prefix: None,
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
        host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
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
        host.mark_node_flags(NodeFlags::RECOVERED_AT_END);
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
    } else if let Some(spec) = host.resolve_builtin_control_seq(rhs_cs) {
        let body: Arc<[MacroBodyPiece]> = Arc::from([]);
        let witness =
            UserControlSeqDef::compute_witness(&lhs_cs, false, Some(spec.id), 0, None, None, &body);
        UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: false,
            is_unexpandable_token: true,
            frozen_element: Some(spec.id),
            arity: 0,
            opt_default: None,
            leading_prefix: None,
            param_delimiters: None,
            body,
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        }
    } else {
        let body: Arc<[MacroBodyPiece]> = Arc::from([]);
        let witness = UserControlSeqDef::compute_witness(&lhs_cs, true, None, 0, None, None, &body);
        UserControlSeqDef {
            name_sym: lhs_sym,
            def_id: None,
            is_undefined_tombstone: true,
            is_unexpandable_token: true,
            frozen_element: None,
            arity: 0,
            opt_default: None,
            leading_prefix: None,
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
        mutates_env: true,
        mutates_container_state: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\begingroup"),
    dispatch: ElementDispatch::Sync(parse_mock_begingroup),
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
        mutates_env: true,
        mutates_container_state: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\endgroup"),
    dispatch: ElementDispatch::Sync(parse_mock_endgroup),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BEGINGROUP_CTRL: ElementSpec = ElementSpec {
    id: ID_BEGINGROUP_CTRL,
    debug_name: "begingroup_ctrl",
    package: PKG_BASE,
    triggers: &[
        TriggerPattern::ControlSeq("begingroupReset"),
        TriggerPattern::ControlSeq("begingroupSandbox"),
    ],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        mutates_env: true,
        mutates_container_state: true,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\begingroupReset / \\begingroupSandbox"),
    dispatch: ElementDispatch::Sync(parse_mock_begingroup_ctrl),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_BEGIN_ENV: ElementSpec = ElementSpec {
    id: ID_BEGIN_ENV,
    debug_name: "begin_env",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("begin")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::OpenNamed(DYCK_ENV),
        body: BodyStructure::Grid {
            cell_sep: BarrierMask::CELL_AMP,
            row_sep: BarrierMask::ROW_BRK,
        },
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\begin{env}"),
    dispatch: stacked_element!(parse_mock_begin_env),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_END_ENV: ElementSpec = ElementSpec {
    id: ID_END_ENV,
    debug_name: "end_env",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("end")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        dyck: DyckContribution::CloseNamed(DYCK_ENV),
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\end{env}"),
    dispatch: ElementDispatch::Sync(parse_misplaced_closer),
    finalize_split: None,
    lsp: ElementLspHooks::NONE,
};

static ELEM_ROW_BRK: ElementSpec = ElementSpec {
    id: ID_ROW_BRK,
    debug_name: "row_brk",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("\\")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: ElementAlgebra {
        barrier: BarrierMask::ROW_BRK,
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\\\"),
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
        dyck: DyckContribution::OpenCustom(DYCK_LEFT_RIGHT),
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
        dyck: DyckContribution::CloseCustom(DYCK_LEFT_RIGHT),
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
    finalize_split: Some(tex_fraction_split_finalizer),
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
    finalize_split: Some(tex_fraction_split_finalizer),
    lsp: ElementLspHooks::NONE,
};

static ELEM_FAST_RM: ElementSpec = ElementSpec {
    id: ID_FAST_RM,
    debug_name: "rm",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("rm")],
    active_modes: ModeMask::MATH_AND_TEXT,
    role: ElementRole::ScopeSwitch,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\rm"),
    dispatch: ElementDispatch::FastStyleSwitch(StyleMutation::Font(FontChoice::Roman)),
    finalize_split: None,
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
    algebra: ElementAlgebra {
        opaque_lex: true,
        opaque_rule: Some(HostOpaqueRule::BracedRawArg),
        ..PURE_ALG
    },
    slots: &[],
    doc: default_doc("\\color{name}"),
    dispatch: ElementDispatch::Sync(parse_mock_color_switch),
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
        opaque_rule: Some(HostOpaqueRule::VerbDelimiter { allow_star: true }),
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
        raw_arg_rule: Some(crate::parse::element::RawArgScanRule::HeadParamsAndBracedBody),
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
        raw_arg_rule: Some(crate::parse::element::RawArgScanRule::AliasAssignment),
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

static ELEM_BETA: ElementSpec = ElementSpec {
    id: ID_BETA,
    debug_name: "beta",
    package: PKG_BASE,
    triggers: &[TriggerPattern::ControlSeq("beta")],
    active_modes: ModeMask::MATH,
    role: ElementRole::Atom,
    algebra: PURE_ALG,
    slots: &[],
    doc: default_doc("\\beta"),
    dispatch: ElementDispatch::FastSymbol {
        ch: '\u{03B2}',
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
    &ELEM_BEGINGROUP_CTRL,
    &ELEM_BEGIN_ENV,
    &ELEM_END_ENV,
    &ELEM_ROW_BRK,
    &ELEM_FRAC,
    &ELEM_SQRT,
    &ELEM_LEFT,
    &ELEM_MIDDLE,
    &ELEM_RIGHT,
    &ELEM_OVER,
    &ELEM_CHOOSE,
    &ELEM_FAST_RM,
    &ELEM_STYLE_SWITCH,
    &ELEM_COLOR_SWITCH,
    &ELEM_SUP_SUB,
    &ELEM_PRIME,
    &ELEM_LIMITS,
    &ELEM_VERB,
    &ELEM_DEF,
    &ELEM_LET,
    &ELEM_ALPHA,
    &ELEM_BETA,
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
            parse_strict_via_full(src, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp).expect(src);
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
    let batch_err = parse_strict_via_full(err_src, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp)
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
    let mut comp_cache = ComposeCache::new();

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

    // 1. `\left(\color{red} a \middle| b \right)`: `etex.ch` `[48.1191]` `unsave` + `push_math`
    //    keeps `RED_PAINT` in segment 0 and emits a 0-len `PaintToken::Inherit` reset at the start
    //    of segment 1 (leaving `compose/rules.rs` untouched in Phase 1 per `Claude #4872751382`)!
    let f_color = parse_full(
        r"\left(\color{red} a \middle| b \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f_color.notices.is_empty());
    let SemanticKind::Row { items: c_top, .. } = &f_color.program.root.kind else {
        panic!("expected root Row");
    };
    let SemanticKind::DelimGroup {
        segments: c_segs, ..
    } = &c_top[0].node.kind
    else {
        panic!("expected DelimGroup");
    };
    let SemanticKind::Row { items: cs0, .. } = &c_segs[0].node.kind else {
        panic!("expected seg0 Row");
    };
    let SemanticKind::Row { items: cs1, .. } = &c_segs[1].node.kind else {
        panic!("expected seg1 Row");
    };
    assert!(matches!(
        cs0[0].node.kind,
        SemanticKind::StyleChange {
            ink: Some(RED_PAINT),
            ..
        }
    ));
    assert!(matches!(
        cs1[0].node.kind,
        SemanticKind::StyleChange {
            ink: Some(PaintToken::Inherit),
            ..
        }
    ));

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

    // 3. `\left(\scriptstyle a \middle| b \right)`: `\scriptstyle` persists across `\middle` onto segment 1!
    let f_script = parse_full(
        r"\left(\scriptstyle a \middle| b \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let SemanticKind::Row { items: sc_top, .. } = &f_script.program.root.kind else {
        panic!("expected root Row");
    };
    let SemanticKind::DelimGroup {
        segments: sc_segs, ..
    } = &sc_top[0].node.kind
    else {
        panic!("expected DelimGroup");
    };
    let SemanticKind::Row { items: sc_s1, .. } = &sc_segs[1].node.kind else {
        panic!("expected seg1 Row");
    };
    assert!(matches!(
        sc_s1[0].node.kind,
        SemanticKind::StyleChange {
            style: Some(MathLevel::Script),
            ..
        }
    ));

    // Also verify `unsave` pops local `\def` across `\middle`:
    let f_mid_def = parse_full(
        r"\left(\def\loc{1} \loc \middle| \loc \right)",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f_mid_def.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::UNDEFINED_CONTROL_SEQ.0),
        "local \\def before \\middle must be popped by etex.ch unsave!"
    );

    // 4. `{\color{red} a \over b}` and `a \over b \over c` verified through untouched `compose_root`:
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

#[derive(Debug, PartialEq, Eq)]
enum CanonicalGreenChild {
    Token {
        kind: LexAtomKind,
        role: RoleTag,
        sem_class: SemTokClass,
        len: u32,
        hash128: u128,
        text: String,
    },
    Node(CanonicalGreenNode),
}

#[derive(Debug, PartialEq, Eq)]
struct CanonicalGreenNode {
    elem_id: ElementId,
    role: RoleTag,
    entry_mode: LexMode,
    byte_len: u32,
    dyck: super::core::DyckSummary,
    children: Vec<CanonicalGreenChild>,
}

fn canonicalize_syntax_node(node: &SyntaxNode, rope: &TextRope, base: u32) -> CanonicalGreenNode {
    let mut flat_children = Vec::new();
    let mut stack: Vec<(&SyntaxChunk, u32)> = vec![(node.chunks.as_ref(), base)];
    while let Some((cur, c_base)) = stack.pop() {
        match &cur.payload {
            ChunkPayload::Internal { children, .. } => {
                let mut sub_end = c_base + cur.summary.byte_len;
                for c in children.iter().rev() {
                    sub_end -= c.summary.byte_len;
                    stack.push((c.as_ref(), sub_end));
                }
            }
            ChunkPayload::Leaf(kids) => {
                let mut k_base = c_base;
                for kid in kids {
                    let k_len = kid.byte_len();
                    match kid {
                        SyntaxChild::Token(t) => flat_children.push(CanonicalGreenChild::Token {
                            kind: t.kind,
                            role: t.role,
                            sem_class: t.sem_class,
                            len: t.len,
                            hash128: t.hash128,
                            text: rope.slice_to_cow(k_base..k_base + t.len).into_owned(),
                        }),
                        SyntaxChild::Node(n) => flat_children.push(CanonicalGreenChild::Node(
                            canonicalize_syntax_node(n, rope, k_base),
                        )),
                    }
                    k_base += k_len;
                }
            }
        }
    }
    CanonicalGreenNode {
        elem_id: node.elem_id,
        role: node.role,
        entry_mode: node.entry_mode,
        byte_len: node.byte_len,
        dyck: node.chunks.summary.dyck.clone(),
        children: flat_children,
    }
}

fn reconstruct_green_text(node: &CanonicalGreenNode, out: &mut String) {
    for c in &node.children {
        match c {
            CanonicalGreenChild::Token { text, .. } => out.push_str(text),
            CanonicalGreenChild::Node(sub) => reconstruct_green_text(sub, out),
        }
    }
}

fn assert_edit_matches_cold(
    prev: &crate::parse::ParsedFormula,
    model: &mut String,
    del: std::ops::Range<usize>,
    ins: &str,
    env: &BindingEnv,
    cache: &mut ParseCache,
) -> crate::parse::ParsedFormula {
    let prev_str = model.clone();
    let del_dbg = del.clone();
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

    // 1. Rope & Semantic IR equivalence:
    assert_eq!(
        inc.rope.slice_to_cow(0..inc.rope.byte_len()),
        model.as_str()
    );
    assert_eq!(
        inc.program.root, cold.program.root,
        "incremental vs cold Semantic IR diverged!\n  prev=`{prev_str}`\n  del={del_dbg:?} ins={ins:?}\n  next=`{model}`\n  stats={:?}",
        inc.stats
    );

    // 2. Notice equivalence (`code`, `level`, `reason`, `span`, `source`):
    assert_eq!(
        inc.notices.len(),
        cold.notices.len(),
        "incremental vs cold notices diverged on `{model}`: inc={:?} vs cold={:?}",
        inc.notices,
        cold.notices
    );
    for (na, nb) in inc.notices.iter().zip(cold.notices.iter()) {
        assert_eq!(na.code, nb.code, "notice code mismatch on `{model}`");
        assert_eq!(na.level, nb.level, "notice level mismatch on `{model}`");
        assert_eq!(na.reason, nb.reason, "notice reason mismatch on `{model}`");
        assert_eq!(na.span, nb.span, "notice span mismatch on `{model}`");
        assert_eq!(na.source, nb.source, "notice source mismatch on `{model}`");
    }

    // 3. `SymbolTable` (`defs`, `refs`, `expansions`) equivalence (`Codex #4872117233`, `Claude #4874302301`):
    let norm_defs = |f: &crate::parse::ParsedFormula| -> Vec<_> {
        f.symbols
            .defs
            .iter()
            .map(|d| {
                (
                    d.id,
                    d.namespace,
                    f.env_after_recovered.resolve_symbol_arc(d.symbol),
                    d.name_span,
                    d.decl_span,
                    d.scope,
                    d.parent_scope,
                    d.is_global,
                    d.preview.as_ref().to_owned(),
                )
            })
            .collect()
    };
    let norm_refs = |f: &crate::parse::ParsedFormula| -> Vec<_> {
        f.symbols
            .refs
            .iter()
            .map(|r| {
                (
                    r.id,
                    r.namespace,
                    f.env_after_recovered.resolve_symbol_arc(r.symbol),
                    r.span,
                    r.scope,
                    r.target_def,
                )
            })
            .collect()
    };
    assert_eq!(
        norm_defs(&inc),
        norm_defs(&cold),
        "incremental vs cold SymbolTable.defs diverged on `{model}`"
    );
    assert_eq!(
        norm_refs(&inc),
        norm_refs(&cold),
        "incremental vs cold SymbolTable.refs diverged on `{model}`"
    );
    assert_eq!(
        inc.symbols.expansions, cold.symbols.expansions,
        "incremental vs cold SymbolTable.expansions diverged on `{model}`"
    );

    // 4. `NodeSemanticIndex` equivalence (`Codex #4872117247`, `Claude #4872755585`):
    assert!(
        inc.sem_index
            .lookup(&inc.syntax_root)
            .is_some_and(|s| Arc::ptr_eq(s, &inc.program.root)),
        "inc.sem_index must map inc.syntax_root to inc.program.root on `{model}`"
    );
    assert_eq!(
        collect_indexed_nodes_with_spans(&inc),
        collect_indexed_nodes_with_spans(&cold),
        "incremental vs cold NodeSemanticIndex diverged on `{model}`"
    );

    // 5. `env_after_recovered` and `env_at_first_error` semantic equivalence:
    assert!(
        inc.env_after_recovered
            .semantically_eq(&cold.env_after_recovered),
        "incremental vs cold env_after_recovered diverged on `{model}`"
    );
    assert_eq!(
        inc.env_at_first_error.is_some(),
        cold.env_at_first_error.is_some(),
        "incremental vs cold env_at_first_error presence diverged on `{model}`"
    );
    if let (Some(ea), Some(eb)) = (&inc.env_at_first_error, &cold.env_at_first_error) {
        assert!(
            ea.semantically_eq(eb),
            "incremental vs cold env_at_first_error bindings diverged on `{model}`"
        );
    }

    // 6. Canonical flattened `SyntaxNode` green CST & lossless source round-trip equivalence:
    let canon_inc = canonicalize_syntax_node(&inc.syntax_root, &inc.rope, 0);
    let canon_cold = canonicalize_syntax_node(&cold.syntax_root, &cold.rope, 0);
    let mut roundtrip = String::with_capacity(model.len());
    reconstruct_green_text(&canon_inc, &mut roundtrip);
    assert_eq!(
        roundtrip,
        model.as_str(),
        "lossless green token round-trip failed on `{model}`"
    );
    assert_eq!(
        canon_inc, canon_cold,
        "incremental vs cold canonical SyntaxNode CST diverged on `{model}`"
    );

    inc
}

fn collect_indexed_nodes_with_spans(
    f: &crate::parse::ParsedFormula,
) -> Vec<(u32, u32, ElementId, SemanticNode)> {
    let mut out = Vec::new();
    if let Some(root_sem) = f.sem_index.lookup(&f.syntax_root) {
        out.push((
            0,
            f.syntax_root.byte_len,
            f.syntax_root.elem_id,
            (**root_sem).clone(),
        ));
    }
    let mut stack: Vec<(&SyntaxChunk, u32)> = vec![(f.syntax_root.chunks.as_ref(), 0)];
    while let Some((chunk, base)) = stack.pop() {
        match &chunk.payload {
            ChunkPayload::Internal { children, .. } => {
                let mut sub_end = base + chunk.summary.byte_len;
                for c in children.iter().rev() {
                    sub_end -= c.summary.byte_len;
                    stack.push((c.as_ref(), sub_end));
                }
            }
            ChunkPayload::Leaf(kids) => {
                let mut cur = base;
                for kid in kids {
                    let klen = kid.byte_len();
                    if let SyntaxChild::Node(n) = kid {
                        if let Some(sem) = f.sem_index.lookup(n) {
                            out.push((cur, klen, n.elem_id, (**sem).clone()));
                        }
                        stack.push((n.chunks.as_ref(), cur));
                    }
                    cur += klen;
                }
            }
        }
    }
    out.sort_by_key(|(s, len, id, _)| (*s, std::cmp::Reverse(*len), id.0));
    out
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
        Some(ErrorId::MISSING_CLOSE_BRACE.0)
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
            // `MAX_NESTING = 800` counts 1 level per TeX group/argument (`Claude #4876707506`),
            // so 800 nested `\frac{...}{1}` succeeds in O(1) machine stack on a 2 MiB thread!
            let mut ok_nested = "x".to_owned();
            for _ in 0..800 {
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
                "expected 800-deep \\frac to succeed on 2 MiB stack, got {:?}",
                parsed_ok.notices
            );

            // 801 nested `\frac{...}{1}` (`logical_depth = 801 > 800 = MAX_NESTING`) triggers `FormulaNestedTooDeep`:
            let too_deep = format!(r"\frac{{{ok_nested}}}{{1}}");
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

// ============================================================================
// 11. Codex Round-1 Regression Tests (`#4872117203`..`#4872117247`)
// ============================================================================

#[test]
fn gdef_inside_nested_groups_preserves_undo_frame_markers() {
    // Regression for Codex #4872117203: `\gdef\a{2}` inside an inner group must NOT shift
    // `undo_log` indices past the inner group's `undo_frames` mark, so inner `\def\b{3}` MUST
    // still be undone when the inner group closes!
    let mut cache = ParseCache::new(701);
    let env = mock_env();
    let src = r"{\def\a{1}{\gdef\a{2}\def\b{3}}\a + \b} + \a";
    let full = parse_full(src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);

    // Exactly one strict error: `\b` is undefined outside the inner group!
    assert_eq!(
        full.notices.len(),
        1,
        "expected only \\b undefined outside inner group, got {:?}",
        full.notices
    );
    assert_eq!(full.notices[0].code, ErrorId::UNDEFINED_CONTROL_SEQ.0);
    assert!(
        full.notices[0].reason.contains(r"\b"),
        "expected undefined \\b, got {:?}",
        full.notices[0]
    );

    // Also verify `Sink::Batch` agrees (`INV-2`):
    let mut batch_env = mock_env();
    let batch_err = parse_strict_via_full(src, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp)
        .expect_err("batch must fail on undefined \\b outside inner group");
    assert_eq!(batch_err.0, ErrorId::UNDEFINED_CONTROL_SEQ);

    // Verify valid global override without `\b` expands `\a` to `2` both inside outer group and at root:
    let ok_src = r"{\def\a{1}{\gdef\a{2}\def\b{3}}\a} + \a";
    let ok_parsed = parse_full(ok_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let expected = parse_full("{2} + 2", &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(ok_parsed.notices.is_empty());
    fn collect_raw_syms(node: &SemanticNode, out: &mut Vec<char>) {
        match &node.kind {
            SemanticKind::Sym { raw_ch, .. } => out.push(*raw_ch),
            SemanticKind::Row { items, .. } => {
                for it in items.iter() {
                    collect_raw_syms(&it.node, out);
                }
            }
            _ => {}
        }
    }
    let mut syms_ok = Vec::new();
    let mut syms_exp = Vec::new();
    collect_raw_syms(&ok_parsed.program.root, &mut syms_ok);
    collect_raw_syms(&expected.program.root, &mut syms_exp);
    assert_eq!(syms_ok, vec!['2', '+', '2']);
    assert_eq!(syms_ok, syms_exp);
}

#[test]
fn cloned_binding_env_epoch_lineage_invalidates_edited_macro_across_cached_chunks() {
    // Regression for Codex #4872117209: two parses cloning the same base `env` and each executing
    // one `\def` must NEVER collide `(owner_id, lineage_id, EnvEpoch)` and bypass `read_set`!
    let env = mock_env();
    let mut cache = ParseCache::new(702);
    let filler = (0..50)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    let mut src = format!(r"\def\m{{\alpha}} + {filler} + \m");
    let first = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(first.notices.is_empty());

    let alpha_pos = src.find(r"\alpha").unwrap();
    let updated = assert_edit_matches_cold(
        &first,
        &mut src,
        alpha_pos..(alpha_pos + r"\alpha".len()),
        r"\beta",
        &env,
        &mut cache,
    );
    assert!(updated.notices.is_empty());
}

#[test]
fn parse_and_memoize_slice_multi_leaf_dirty_insert_caches_per_leaf_items() {
    // Regression for Codex #4872117222: when `parse_and_memoize_slice` parses a dirty slice
    // spanning > 32 green children (multiple B=32 leaves), each leaf must cache ONLY its own
    // 0-origin `SemanticItem`s (never duplicating earlier leaves' items under the final leaf!).
    let env = mock_env();
    let mut cache = ParseCache::new(703);
    let tail = (0..45)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut src = format!(r"\gdef\k{{1}} + x_0 + {tail}");
    let cur = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);

    // Replace `x_0` with 55 items (> 110 green children -> 3+ leaves inside `parse_and_memoize_slice`):
    let multi_leaf_insert = (0..55)
        .map(|i| format!("b_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let x0_pos = src.find("x_0").unwrap();
    let after_insert = assert_edit_matches_cold(
        &cur,
        &mut src,
        x0_pos..(x0_pos + "x_0".len()),
        &multi_leaf_insert,
        &env,
        &mut cache,
    );

    // Now edit `\gdef\k{1}` -> `\gdef\k{2}` at the front so `rewalk_root_with_chunk_cache` hits
    // `ParseCache` on every leaf memoized by the multi-leaf insert above!
    let k1_pos = src.find("{1}").unwrap();
    let after_reuse = assert_edit_matches_cold(
        &after_insert,
        &mut src,
        k1_pos..(k1_pos + "{1}".len()),
        "{2}",
        &env,
        &mut cache,
    );
    assert!(
        after_reuse.stats.ir_reused >= 80,
        "expected multi-leaf cached reuse across b_0..b_54 and tail, got {:?}",
        after_reuse.stats
    );
}

#[test]
fn splice_root_window_and_cache_rewalk_preserve_symbol_table_records() {
    // Regression for Codex #4872117233: `splice_root_window` must preserve untouched left and
    // shifted right `SymbolTable` records (reachable when pure macros from `env_in` expand in
    // untouched sibling chunks!), and `rewalk_root_with_chunk_cache` must replay `rel_symbols`!
    let mut cache = ParseCache::new(704);
    let preamble = parse_full(
        r"\gdef\ext{\alpha + 1}",
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    let env_with_ext = preamble.env_after_recovered;

    let filler = (0..80)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut pure_src = format!(r"\ext + {filler} + \ext");
    let pure_init = parse_full(
        &pure_src,
        &MOCK_REGISTRY,
        &env_with_ext,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(pure_init.symbols.refs.len(), 2);
    assert_eq!(pure_init.symbols.expansions.len(), 2);

    // Pure middle edit takes `splice_root_window` (`Recomb::BalancedWindow`):
    let mid_pos = pure_src.find("a_{40}").unwrap();
    let pure_after = assert_edit_matches_cold(
        &pure_init,
        &mut pure_src,
        mid_pos..(mid_pos + "a_{40}".len()),
        "a_{40000}",
        &env_with_ext,
        &mut cache,
    );
    assert!(pure_after.stats.cst_reused > 100);
    assert_eq!(pure_after.symbols.refs.len(), 2);
    assert_eq!(pure_after.symbols.expansions.len(), 2);

    // Impure formula with in-formula `\def\loc{\beta}` and middle edit inserting a new `\def\mid{9}`
    // (shifting the right-hand `DefRecord` / `RefRecord` IDs across `ParseCache` hits!):
    let base_env = mock_env();
    let mut impure_src = format!(r"\def\loc{{\beta}} + {filler} + \def\tail{{7}} + \loc + \tail");
    let impure_init = parse_full(
        &impure_src,
        &MOCK_REGISTRY,
        &base_env,
        &mut cache,
        MathLevel::Disp,
    );
    let mid_pos2 = impure_src.find("a_{40}").unwrap();
    let impure_after = assert_edit_matches_cold(
        &impure_init,
        &mut impure_src,
        mid_pos2..(mid_pos2 + "a_{40}".len()),
        r"\def\mid{9} + \mid + a_{40}",
        &base_env,
        &mut cache,
    );
    assert_eq!(impure_after.symbols.defs.len(), 3);
    assert_eq!(impure_after.symbols.refs.len(), 3);
}

#[test]
fn incremental_splice_and_cache_rewalk_preserve_full_node_semantic_index() {
    // Regression for Codex #4872117247: both `splice_root_window` and `rewalk_root_with_chunk_cache`
    // must keep `sem_index.lookup(&syntax_root)` AND every retained left/right `SyntaxNode` (`\frac`,
    // scripts, groups) mapped in `NodeSemanticIndex`!
    let env = mock_env();
    let mut cache = ParseCache::new(705);
    let filler = (0..80)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    // 1. `splice_root_window` path:
    let mut pure_src = format!(r"\frac{{1}}{{2}} + {filler} + \frac{{3}}{{4}}");
    let pure_init = parse_full(&pure_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let mid_pos = pure_src.find("a_{40}").unwrap();
    let pure_inc = assert_edit_matches_cold(
        &pure_init,
        &mut pure_src,
        mid_pos..(mid_pos + "a_{40}".len()),
        r"\frac{5}{6}",
        &env,
        &mut cache,
    );
    assert!(pure_inc.stats.cst_reused > 100);

    // 2. `rewalk_root_with_chunk_cache` path:
    let mut impure_src = format!(r"\gdef\k{{1}} + \frac{{1}}{{2}} + {filler} + \frac{{3}}{{4}}");
    let impure_init = parse_full(
        &impure_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let mid_pos2 = impure_src.find("a_{40}").unwrap();
    let impure_inc = assert_edit_matches_cold(
        &impure_init,
        &mut impure_src,
        mid_pos2..(mid_pos2 + "a_{40}".len()),
        r"\frac{5}{6}",
        &env,
        &mut cache,
    );
    assert!(impure_inc.stats.ir_reused >= 60);
}

// ============================================================================
// 12. Claude Round-1 Regression Suite & Randomized Differential Fuzzing
// ============================================================================

#[test]
fn claude_round1_rm_empty_edit_and_style_write_flags() {
    // Exact reproduction of Claude #4872751275: `\rm` mutates `GroupFrame.group_style.font`
    // without emitting a `SemanticKind::StyleChange` item; an empty edit `106..106 -> ""` on a
    // multi-chunk formula MUST preserve Roman styling across all downstream atoms!
    let env = mock_env();
    let mut cache = ParseCache::new(801);
    let tail = (0..40)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut src = format!(r"\rm + {tail}");
    let init = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(init.notices.is_empty());
    assert!(
        init.syntax_root.flags.contains(NodeFlags::HAS_STYLE_WRITE),
        "unbraced top-level \\rm must mark syntax_root with HAS_STYLE_WRITE"
    );

    // Exact empty edit `106..106 -> ""` (reproduces Claude #4872751275 and memoizes Roman chunks):
    let probe_off = 106.min(src.len());
    let mut cur =
        assert_edit_matches_cold(&init, &mut src, probe_off..probe_off, "", &env, &mut cache);
    // Subsequent edit hits `ParseCache` under `Roman` `entry_style`:
    cur = assert_edit_matches_cold(&cur, &mut src, probe_off..probe_off, "", &env, &mut cache);
    assert!(
        cur.stats.ir_reused >= 20,
        "rewalk_root_with_chunk_cache must hit ParseCache under Roman entry_style, got {:?}",
        cur.stats
    );

    // Deleting top-level `\rm + ` must revert all 40 downstream `a_{i}` atoms to DefaultMath italic!
    cur = assert_edit_matches_cold(&cur, &mut src, 0..r"\rm + ".len(), "", &env, &mut cache);
    assert!(
        !cur.syntax_root.flags.contains(NodeFlags::HAS_STYLE_WRITE),
        "deleting top-level \\rm must clear HAS_STYLE_WRITE on syntax_root"
    );

    // Re-inserting `\rm + ` at `0..0` must re-style all 40 downstream `a_{i}` atoms!
    cur = assert_edit_matches_cold(&cur, &mut src, 0..0, r"\rm + ", &env, &mut cache);
    assert!(cur.syntax_root.flags.contains(NodeFlags::HAS_STYLE_WRITE));

    // Conversely, braced `{\rm x} + a_0 + ... + a_39` clears `HAS_STYLE_WRITE` on the closed brace container!
    let braced_src = format!(r"{{\rm x}} + {tail}");
    let braced = parse_full(
        &braced_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        !braced
            .syntax_root
            .flags
            .contains(NodeFlags::HAS_STYLE_WRITE),
        "braced {{\\rm x}} must clear SCOPED_CONTAINER_FLAGS (HAS_STYLE_WRITE) on outer node"
    );
}

#[test]
fn claude_round1_color_opaque_frac_and_stray_close_brace() {
    // Exact reproduction of Claude #4872751310:
    // `\color{red}\alpha` -> replace `d` (byte 9..10) with `\frac{a}{b}` -> `\color{re\frac{a}{b}}\alpha`!
    let env = mock_env();
    let mut cache = ParseCache::new(802);

    let mut src = r"\color{red}\alpha".to_owned();
    let init = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(init.notices.is_empty());

    // With brace-balanced `BracedRawArg` (`Claude #4876675890`), `{re\frac{a}{b}}` is balanced (`OK`),
    // whereas adding an extra `}` (`\color{re\frac{a}{b}}}\alpha`) triggers `EXTRA_CLOSE_LOOKING`:
    let after = assert_edit_matches_cold(&init, &mut src, 9..10, r"\frac{a}{b}", &env, &mut cache);
    assert_eq!(src, r"\color{re\frac{a}{b}}\alpha");
    assert!(after.notices.is_empty());

    let after_stray = assert_edit_matches_cold(&after, &mut src, 21..21, "}", &env, &mut cache);
    assert_eq!(src, r"\color{re\frac{a}{b}}}\alpha");
    assert_eq!(
        after_stray.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::EXTRA_CLOSE_MISSING_OPEN.0)
    );

    // Also test stray `}` inserted into both pure multi-chunk formulas (`splice_root_window`)
    // and impure multi-chunk formulas (`parse_and_memoize_slice` inside `rewalk_root_with_chunk_cache`):
    let filler = (0..45)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    let mut pure_src = format!("x + {filler}");
    let pure_init = parse_full(&pure_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let p_mid = pure_src.find("a_{20}").unwrap();
    let pure_stray = assert_edit_matches_cold(
        &pure_init,
        &mut pure_src,
        p_mid..p_mid,
        "} + ",
        &env,
        &mut cache,
    );
    assert_eq!(
        pure_stray.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::EXTRA_CLOSE_MISSING_OPEN.0)
    );

    let mut impure_src = format!(r"\gdef\k{{1}} + {filler}");
    let impure_init = parse_full(
        &impure_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let i_mid = impure_src.find("a_{20}").unwrap();
    let impure_stray = assert_edit_matches_cold(
        &impure_init,
        &mut impure_src,
        i_mid..i_mid,
        "} + ",
        &env,
        &mut cache,
    );
    assert_eq!(
        impure_stray.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::EXTRA_CLOSE_MISSING_OPEN.0)
    );
}

#[test]
fn claude_round1_persistent_begingroup_across_formulas() {
    // Verifies MathJax `Begingroup.test.ts` (`suite.tsv:1120-1154`) semantics (`Claude #4872751335`):
    // 1. Unclosed `\begingroup a` is valid (`0` notices) and persists in `env_after_recovered`!
    let mut cache = ParseCache::new(803);
    let f1 = parse_full(
        r"\def\x{\alpha} \begingroup \def\x{\beta} \x",
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        f1.notices.is_empty(),
        "unclosed \\begingroup must NOT emit an error, got {:?}",
        f1.notices
    );

    // 2. Subsequent formula inherits `\x -> \beta`, pops `\endgroup`, and restores `\x -> \alpha`!
    let f2 = parse_full(
        r"\x + \endgroup \x",
        &MOCK_REGISTRY,
        &f1.env_after_recovered,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f2.notices.is_empty());
    let f2_expected = parse_full(
        r"\beta + \alpha",
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    let SemanticKind::Row { items: f2_it, .. } = &f2.program.root.kind else {
        panic!("expected Row");
    };
    let SemanticKind::Row { items: exp_it, .. } = &f2_expected.program.root.kind else {
        panic!("expected Row");
    };
    assert_eq!(f2_it[0].node.kind, exp_it[0].node.kind);
    assert_eq!(f2_it[2].node.kind, exp_it[2].node.kind);

    // 3. Extra `\endgroup` after stack is empty emits `MissingBegingroup`!
    let f3 = parse_full(
        r"a \endgroup",
        &MOCK_REGISTRY,
        &f2.env_after_recovered,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f3.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::MISSING_BEGINGROUP.0)
    );

    // 4. `\gdef` inside `\begingroup` survives `\endgroup` & `\begingroupReset`!
    let f4 = parse_full(
        r"\begingroup \def\loc{1} \gdef\glob{\beta} \begingroupReset \glob",
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    assert!(f4.notices.is_empty());
    let f4_loc = parse_full(
        r"\loc",
        &MOCK_REGISTRY,
        &f4.env_after_recovered,
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f4_loc.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::UNDEFINED_CONTROL_SEQ.0)
    );

    // 5. `\begingroupSandbox` blocks `\endgroup` from popping outer host `\begingroup`:
    let f5 = parse_full(
        r"\begingroup \def\outer{1} \begingroupSandbox \endgroup",
        &MOCK_REGISTRY,
        &mock_env(),
        &mut cache,
        MathLevel::Disp,
    );
    assert_eq!(
        f5.first_strict_error().map(|(n, _)| n.code),
        Some(ErrorId::MISSING_BEGINGROUP.0)
    );
}

#[test]
fn claude_round1_text_rope_crlf_and_standalone_cr_across_leaves() {
    // Regression for Claude #4872751396: standalone `\r`, `\r\n` split across leaf boundaries,
    // and `\n` must maintain exact 4-metric UTF-8/16/32 `(line, col)` bijections across edits!
    let mut model = String::new();
    for i in 0..90 {
        let sep = match i % 3 {
            0 => "\r\n",
            1 => "\r",
            _ => "\n",
        };
        model.push_str(&format!("line_{i}_α_🧪_𝔸{sep}"));
    }
    let mut rope = TextRope::from_str_slice(&model);
    assert!(rope.chunks_in_range(0..rope.byte_len()).count() >= 2);

    // Explicitly split and join `\r` and `\n` at multiple positions:
    let mut rng: u64 = 0xC0DE_CAFE_1234_5678;
    let next_u64 = |state: &mut u64| -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };

    let pieces = [
        "\r",
        "\n",
        "\r\n",
        "\r\r\n\n",
        "x + α\r",
        "\ny_🧪",
        "𝔸\r\nz",
        "",
    ];

    for _ in 0..200 {
        let len = model.len();
        let mut a = if len == 0 {
            0
        } else {
            (next_u64(&mut rng) as usize) % (len + 1)
        };
        while a < len && !model.is_char_boundary(a) {
            a += 1;
        }
        let mut b = a + ((next_u64(&mut rng) as usize) % (16.min(len - a + 1)));
        b = b.min(len);
        while b < len && !model.is_char_boundary(b) {
            b += 1;
        }
        let ins = pieces[(next_u64(&mut rng) as usize) % pieces.len()];
        rope = rope.edit((a as u32)..(b as u32), ins);
        model.replace_range(a..b, ins);
        assert_eq!(rope.slice_to_cow(0..rope.byte_len()), model);
    }

    // Check every valid UTF-8 boundary (excluding mid-`\r\n`) across all 3 LSP `CodeUnit`s:
    for (off, _) in model
        .char_indices()
        .step_by(7)
        .chain(std::iter::once((model.len(), '\0')))
    {
        let mid_crlf = off > 0
            && off < model.len()
            && model.as_bytes()[off - 1] == b'\r'
            && model.as_bytes()[off] == b'\n';
        if mid_crlf {
            continue;
        }
        for unit in [CodeUnit::Utf8, CodeUnit::Utf16, CodeUnit::Utf32] {
            let expected = oracle_lsp_byte_to_line_col(&model, off, unit);
            let actual = rope.byte_to_line_col(off as u32, unit);
            assert_eq!(
                actual, expected,
                "CR/CRLF/LF byte_to_line_col mismatch at {off} ({unit:?})"
            );
            assert_eq!(rope.line_col_to_byte(actual.0, actual.1, unit), off as u32);
        }
    }
}

#[test]
fn claude_round1_error_chunk_non_caching_and_slice_watermark_safety() {
    // 1. Regression for Claude #4872751323: error-bearing chunks must NEVER be served from
    //    `ParseCache` with stale `strict_seq` or post-chunk `env_at_first_error`!
    let env = mock_env();
    let mut cache = ParseCache::new(804);
    let filler = (0..45)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut src = format!(r"\gdef\pre{{1}} + {filler} + \badcmd \gdef\post{{2}} + z");
    let cur = parse_full(&src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert_eq!(cur.notices.len(), 1);

    // Edit at the front (`\gdef\pre{1}` -> `\gdef\pre{9}`): the trailing chunk containing
    // `\badcmd \gdef\post{2}` MUST execute live so `env_at_first_error` captures `\pre{9}`
    // BEFORE `\gdef\post{2}` runs!
    let p1 = src.find("{1}").unwrap();
    let cur2 = assert_edit_matches_cold(&cur, &mut src, p1..(p1 + 3), "{9}", &env, &mut cache);
    let frozen = cur2
        .env_at_first_error
        .as_ref()
        .expect("frozen env at \\badcmd");
    assert!(
        frozen
            .lookup_symbol("post")
            .and_then(|s| frozen.get_raw(NamespaceId::CONTROL_SEQ, s))
            .is_none(),
        "post-error \\gdef\\post{{2}} in trailing chunk must NOT leak into env_at_first_error!"
    );

    // Now insert an earlier error at the front so `\badcmd` shifts from `seq: 0` to `seq: 1`:
    let cur3 = assert_edit_matches_cold(&cur2, &mut src, 0..0, r"\firstbad + ", &env, &mut cache);
    assert_eq!(cur3.notices.len(), 2);

    // 2. Regression for Claude #4872751299: unbraced `x^\over`, `\frac\over b`, macro-expanded
    //    top-level `\over`, and macro-expanded `^2` across chunk seams must NEVER panic!
    for tricky in [
        r"a + b + x^\over + c",
        r"a + \frac\over b + c",
        r"\def\ov{\over} a + b \ov c + d",
    ] {
        let mut s = format!("{filler} + {tricky}");
        let f = parse_full(&s, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        let pos = s.find("a_{10}").unwrap();
        let _ = assert_edit_matches_cold(&f, &mut s, pos..(pos + 6), "a_{999}", &env, &mut cache);
    }

    // Macro expanding to `^2` defined in Leaf 0 and invoked at the start of the dirty window:
    let mut macro_mod_src = format!(r"\def\myexp{{^2}} + {filler} + x");
    let mm_init = parse_full(
        &macro_mod_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let end_pos = macro_mod_src.len();
    let _ = assert_edit_matches_cold(
        &mm_init,
        &mut macro_mod_src,
        end_pos..end_pos,
        r"\myexp",
        &env,
        &mut cache,
    );
}

#[test]
fn claude_round1_o1_global_gen_gdef_and_const_indexed_registry() {
    // Regression for Claude #4872754457, #4872754768, #4872751346:
    // 1. Deeply nested groups with repeated `\def` + `\gdef` execute in O(1) via `global_gen`
    //    without scanning/compacting `undo_log`, and never corrupt outer undo frames!
    let mut env = mock_env();
    let mut cache = ParseCache::new(805);
    let sym_x = env.intern_symbol("x");
    let sym_y = env.intern_symbol("y");
    let make_val = |ch: char| {
        let body: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Atom(VirtualAtom {
            kind: LexAtomKind::CharTok,
            text: CompactAtomText::from_str_slice(&ch.to_string()),
            origin_span: RelSpan::new(0, 1),
            frozen_elem: None,
            alias_sym: None,
        })]);
        let witness = UserControlSeqDef::compute_witness("x", false, None, 0, None, None, &body);
        BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
            name_sym: sym_x,
            def_id: None,
            is_undefined_tombstone: false,
            is_unexpandable_token: false,
            frozen_element: None,
            arity: 0,
            opt_default: None,
            leading_prefix: None,
            param_delimiters: None,
            body,
            shape: MacroShapeSummary::default(),
            witness_hash128: witness,
        }))
    };

    let mut delta = crate::parse::ChunkEnvDelta::default();
    for depth in 0..300 {
        env.push_group();
        env.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_x,
            make_val('L'),
            false,
            &mut delta,
        );
        env.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_y,
            make_val('Y'),
            false,
            &mut delta,
        );
        if depth % 3 == 0 {
            env.set_binding(
                NamespaceId::CONTROL_SEQ,
                sym_x,
                make_val('G'),
                true,
                &mut delta,
            );
        }
    }
    for _ in 0..300 {
        env.pop_group();
    }
    assert!(
        env.get_raw(NamespaceId::CONTROL_SEQ, sym_y).is_none(),
        "all 300 local bindings of \\y must be undone cleanly"
    );
    let Some(BindingValue::ControlSeq(final_x)) = env.get_raw(NamespaceId::CONTROL_SEQ, sym_x)
    else {
        panic!("\\x global binding must survive");
    };
    assert!(matches!(
        &final_x.body[0],
        MacroBodyPiece::Atom(va) if va.text.as_str() == "G"
    ));

    // 2. Verify O(1) `ElementRegistry` package priority resolution (`host_extra_pkgs` `-1` > `default` `5`):
    static OVERRIDE_ALPHA: ElementSpec = ElementSpec {
        id: ElementId(90),
        debug_name: "override_alpha",
        package: PKG_EXT,
        triggers: &[TriggerPattern::ControlSeq("alpha")],
        active_modes: ModeMask::MATH,
        role: ElementRole::Atom,
        algebra: PURE_ALG,
        slots: &[],
        doc: default_doc("override \\alpha -> A"),
        dispatch: ElementDispatch::FastSymbol {
            ch: 'A',
            class: SemAtomClass::Ord,
            sym_kind: SymKind::Letter,
        },
        finalize_split: None,
        lsp: ElementLspHooks::NONE,
    };
    static OVERRIDE_PKGS: &[PackageSpec] = &[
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
            elements: &[&OVERRIDE_ALPHA],
        },
    ];
    static OVERRIDE_REG: ElementRegistry = ElementRegistry::new(OVERRIDE_PKGS);

    let host_prio_env = BindingEnv::with_packages(
        9,
        &[(PKG_BASE, 5)],
        &[PKG_EXT],
        crate::parse::element::PkgMask::EMPTY,
    );
    let f_prio = parse_full(
        r"\alpha",
        &OVERRIDE_REG,
        &host_prio_env,
        &mut cache,
        MathLevel::Disp,
    );
    let SemanticKind::Row { items: p_items, .. } = &f_prio.program.root.kind else {
        panic!("expected Row");
    };
    assert!(matches!(
        p_items[0].node.kind,
        SemanticKind::Sym { raw_ch: 'A', .. }
    ));
}

#[test]
fn randomized_differential_incremental_fuzz_single_and_chained_edits() {
    // Randomized differential test harness requested by Claude #4872751310:
    // - 4,000 single-step random edits across short & multi-chunk formulas
    // - 200 x 25-step chained random edit trajectories reusing a single `ParseCache`
    // Asserts bit-for-bit `SemanticNode` IR, `Notice`s, `SymbolTable`, `NodeSemanticIndex`,
    // `BindingEnv` (`env_after_recovered` & `env_at_first_error`), and canonical `SyntaxNode` CST!
    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn pick<'a>(&mut self, slice: &'a [&'a str]) -> &'a str {
            slice[(self.next() as usize) % slice.len()]
        }
        fn range(&mut self, upper: usize) -> usize {
            if upper == 0 {
                0
            } else {
                (self.next() as usize) % upper
            }
        }
    }

    const FRAGMENTS: &[&str] = &[
        "x",
        "y",
        "1",
        " + ",
        " - ",
        " = ",
        r"\alpha ",
        r"\beta ",
        r"\extbeta ",
        r"\sum ",
        r"\sum\limits_0^n ",
        "^2",
        "_1",
        "'",
        "''",
        "{a + b}",
        "{}",
        "{",
        "}",
        "[3]",
        r"\frac{a}{b}",
        r"\frac{1}",
        r"\sqrt{x}",
        r"\sqrt[3]{y}",
        r" \over ",
        r"{\displaystyle a \over b}",
        r"{n \choose k}",
        r"\rm ",
        r"{\rm x}",
        r"\large ",
        r"\displaystyle ",
        r"\scriptstyle ",
        r"\nonscript ",
        r"\color{red}",
        r"\color{blue}",
        r"\color{re\frac{a}{b}}",
        r"\color{unterminated",
        r"\left( a \middle| b \right)",
        r"\left( x + 1 ",
        r"\right)",
        r"\middle|",
        r"\begin{matrix} a & b \\ c & d \end{matrix}",
        r"\begin{matrix} a & b \end{array}",
        " & ",
        r" \\ ",
        r"\verb|raw { } % \frac|",
        r"\verb*|a b|",
        r"\def\m{\alpha + 1}",
        r"\gdef\g{\beta}",
        r"\def\f#1{#1^2}",
        r"\def\myexp{^2}",
        r"\def\myov{\over}",
        r"\let\alias=\alpha ",
        r"\let\myl=\limits ",
        r"\let\dead=\undefined ",
        r"\alias ",
        r"\sum\myl_0^n ",
        r"\opt ",
        r"\opt[q]",
        r"\optpair{z}",
        r"\optpair[q]{z}",
        r"\m ",
        r"\g ",
        r"\f{z}",
        r"\myexp ",
        r"\dead ",
        r"\unknowncmd ",
        r"\begingroup ",
        r"\endgroup ",
        r"\begingroupReset ",
        r"\Ax{p}",
        r"\Un{q}",
        r"\Disp ",
        "% line comment\n",
        "% cr comment\r",
        "% crlf comment\r\n",
        "α",
        "🧪",
    ];

    const EDIT_INSERTS: &[&str] = &[
        "",
        " ",
        "x",
        "+",
        "^2",
        "_0",
        "'",
        "{",
        "}",
        "{z}",
        "[w]",
        "&",
        r"\\",
        r"\rm ",
        r"\color{red}",
        r"\frac{a}{b}",
        r"\over ",
        r"\alpha ",
        r"\beta ",
        r"\m ",
        r"\opt ",
        r"\opt[q]",
        r"\optpair{z}",
        r"\let\alias=\alpha ",
        r"\alias ",
        r"\gdef\g{9}",
        r"\def\m{x_1}",
        r"\left(",
        r"\right)",
        r"\middle|",
        r"\begingroup ",
        r"\endgroup ",
        r"\verb|{|",
        "% c\n",
        "\r\n",
        "\r",
    ];

    fn random_char_range(rng: &mut SplitMix64, s: &str) -> std::ops::Range<usize> {
        let len = s.len();
        if len == 0 {
            return 0..0;
        }
        // Bias 20% empty edits (`pos..pos`), 20% prefix/suffix, 60% arbitrary spans:
        let mode = rng.range(10);
        let mut a = match mode {
            0 => 0,
            1 => len,
            _ => rng.range(len + 1),
        };
        while a < len && !s.is_char_boundary(a) {
            a += 1;
        }
        if mode == 2 || mode == 3 {
            return a..a;
        }
        let max_span = if rng.range(4) == 0 {
            len - a
        } else {
            18.min(len - a)
        };
        let mut b = (a + rng.range(max_span + 1)).min(len);
        while b < len && !s.is_char_boundary(b) {
            b += 1;
        }
        a..b
    }

    let mut rng = SplitMix64(0x2026_0740_F00D_CAFE);
    let mut env = mock_env();
    {
        let mut init_delta = crate::parse::ChunkEnvDelta::default();
        let sym_opt = env.intern_symbol("opt");
        let def_d: Arc<[VirtualAtom]> = Arc::from([VirtualAtom::plain(
            LexAtomKind::CharTok,
            "d",
            RelSpan::new(0, 1),
        )]);
        let body_opt: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
        let w_opt = UserControlSeqDef::compute_witness(
            "opt",
            false,
            None,
            1,
            Some(&def_d),
            None,
            &body_opt,
        );
        env.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_opt,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_opt,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 1,
                opt_default: Some(def_d.clone()),
                leading_prefix: None,
                param_delimiters: None,
                body: body_opt,
                shape: MacroShapeSummary {
                    arity: 1,
                    has_opt_arg: true,
                    ..MacroShapeSummary::default()
                },
                witness_hash128: w_opt,
            })),
            true,
            &mut init_delta,
        );

        let sym_pair = env.intern_symbol("optpair");
        let body_pair: Arc<[MacroBodyPiece]> = Arc::from([
            MacroBodyPiece::Param(0),
            MacroBodyPiece::Atom(VirtualAtom::plain(
                LexAtomKind::CharTok,
                "+",
                RelSpan::new(0, 1),
            )),
            MacroBodyPiece::Param(1),
        ]);
        let w_pair = UserControlSeqDef::compute_witness(
            "optpair",
            false,
            None,
            2,
            Some(&def_d),
            None,
            &body_pair,
        );
        env.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_pair,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_pair,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 2,
                opt_default: Some(def_d),
                leading_prefix: None,
                param_delimiters: None,
                body: body_pair,
                shape: MacroShapeSummary {
                    arity: 2,
                    has_opt_arg: true,
                    ..MacroShapeSummary::default()
                },
                witness_hash128: w_pair,
            })),
            true,
            &mut init_delta,
        );
    }

    // Part A: 4,000 single-step random edits (alternating short formulas and multi-chunk B=32 formulas):
    let mut shared_cache = ParseCache::new(901);
    for case_idx in 0..4_000usize {
        if case_idx % 250 == 0 {
            shared_cache.clear();
        }
        let mut src = String::new();
        if case_idx % 3 == 0 {
            // Multi-chunk formula (> 32 children -> height >= 1 B-tree!):
            let n_items = 36 + rng.range(16);
            for i in 0..n_items {
                if i > 0 {
                    src.push_str(" + ");
                }
                if rng.range(7) == 0 {
                    src.push_str(rng.pick(FRAGMENTS));
                } else {
                    src.push_str(&format!("a_{{{i}}}"));
                }
            }
        } else {
            let count = 1 + rng.range(10);
            for _ in 0..count {
                src.push_str(rng.pick(FRAGMENTS));
            }
        }

        let prev = parse_full(
            &src,
            &MOCK_REGISTRY,
            &env,
            &mut shared_cache,
            MathLevel::Disp,
        );
        let del = random_char_range(&mut rng, &src);
        let ins = rng.pick(EDIT_INSERTS);
        let _ = assert_edit_matches_cold(&prev, &mut src, del, ins, &env, &mut shared_cache);
    }

    // Part B: 200 x 25-step chained random edit trajectories reusing the SAME `ParseCache`:
    let mut traj_cache = ParseCache::new(902);
    for traj in 0..200usize {
        let mut src = if traj % 2 == 0 {
            (0..42)
                .map(|i| format!("x_{{{i}}}"))
                .collect::<Vec<_>>()
                .join(" + ")
        } else {
            let mut s = String::new();
            for _ in 0..(4 + rng.range(8)) {
                s.push_str(rng.pick(FRAGMENTS));
            }
            s
        };
        let mut cur = parse_full(&src, &MOCK_REGISTRY, &env, &mut traj_cache, MathLevel::Disp);
        for _step in 0..25 {
            // Keep trajectory size bounded so 5,000 chained steps complete in ~1-2 seconds:
            if src.len() > 900 {
                let mid = random_char_range(&mut rng, &src);
                let shrink_end = (mid.start + 120).min(src.len());
                let mut e = shrink_end;
                while e < src.len() && !src.is_char_boundary(e) {
                    e += 1;
                }
                cur = assert_edit_matches_cold(
                    &cur,
                    &mut src,
                    mid.start..e,
                    "x",
                    &env,
                    &mut traj_cache,
                );
                continue;
            }
            let del = random_char_range(&mut rng, &src);
            let ins = rng.pick(EDIT_INSERTS);
            cur = assert_edit_matches_cold(&cur, &mut src, del, ins, &env, &mut traj_cache);
        }
    }
}

#[test]
fn codex_round2_gdef_def_replay_frozen_let_stop_multi_token_delim_and_linear_seed() {
    let env = mock_env();
    let mut cache = ParseCache::new(950);

    // 1. Codex #4874206871: `\gdef\a{x}\def\a{y}` inside one cached leaf must replay the trailing
    //    local override `\a = y` on `ParseCache` hit (AND preserve global `\a = x` across `\begingroup`..`\endgroup`!).
    let mut bg_cache = ParseCache::new(951);
    let f_open_bg = parse_full(
        r"\begingroup",
        &MOCK_REGISTRY,
        &env,
        &mut bg_cache,
        MathLevel::Disp,
    );
    let env_in_bg = f_open_bg.env_after_recovered;

    let tail: String = (0..45)
        .map(|i| format!("t_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let mut gdef_def_src = format!(r"\gdef\a{{x}}\def\a{{y}} + \a + {tail} + z_0");
    let step0 = parse_full(
        &gdef_def_src,
        &MOCK_REGISTRY,
        &env_in_bg,
        &mut bg_cache,
        MathLevel::Disp,
    );
    assert!(step0.notices.is_empty());
    // Step 1 memoizes the front leaf `\gdef\a{x}\def\a{y} + ...` via `rewalk_root_with_chunk_cache`:
    let z0_pos = gdef_def_src.rfind("z_0").unwrap();
    let step1 = assert_edit_matches_cold(
        &step0,
        &mut gdef_def_src,
        z0_pos..(z0_pos + 3),
        "z_1",
        &env_in_bg,
        &mut bg_cache,
    );
    // Step 2 hits `ParseCache` on the front leaf containing `\gdef\a{x}\def\a{y}`!
    let z1_pos = gdef_def_src.rfind("z_1").unwrap();
    let step2 = assert_edit_matches_cold(
        &step1,
        &mut gdef_def_src,
        z1_pos..(z1_pos + 3),
        "z_2",
        &env_in_bg,
        &mut bg_cache,
    );
    assert!(
        step2.stats.ir_reused >= 20,
        "expected ParseCache hit on front leaf containing \\gdef\\a{{x}}\\def\\a{{y}}, got {:?}",
        step2.stats
    );
    // Closing `\endgroup` in the next formula must restore the `\gdef\a{x}` global binding (not `y`)!
    let after_endgroup = parse_full(
        r"\endgroup \a",
        &MOCK_REGISTRY,
        &step2.env_after_recovered,
        &mut bg_cache,
        MathLevel::Disp,
    );
    let expected_x = parse_full("x", &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    if let (SemanticKind::Row { items: got_end, .. }, SemanticKind::Row { items: exp_end, .. }) = (
        &after_endgroup.program.root.kind,
        &expected_x.program.root.kind,
    ) {
        assert_eq!(got_end.len(), 1);
        assert_eq!(got_end[0].node.kind, exp_end[0].node.kind);
    } else {
        panic!("expected root Row");
    }

    // Also verify the reverse order `\def\a{y}\gdef\a{x}` inside `{...}` and at root level:
    let mut rev_src = format!(r"\def\a{{y}}\gdef\a{{x}} + \a + {tail} + w_0");
    let r0 = parse_full(&rev_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let w0 = rev_src.rfind("w_0").unwrap();
    let r1 = assert_edit_matches_cold(&r0, &mut rev_src, w0..(w0 + 3), "w_1", &env, &mut cache);
    let w1 = rev_src.rfind("w_1").unwrap();
    let r2 = assert_edit_matches_cold(&r1, &mut rev_src, w1..(w1 + 3), "w_2", &env, &mut cache);
    assert!(r2.stats.ir_reused >= 20);

    // 2. Codex #4874206893: `\let` frozen delimiter & barrier aliases (`\let\r=\right`, `\let\m=\middle`,
    //    `\let\e=\end`) must match stop conditions and record symbol references!
    let mut let_src = format!(
        r"\let\r=\right \let\m=\middle \let\e=\end \left( u \m| v \r) + \begin{{matrix}} a & b \\ c & d \e{{matrix}} + {tail}"
    );
    let parsed_let = parse_full(&let_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    assert!(
        parsed_let.notices.is_empty(),
        "frozen \\let delimiter/barrier aliases should close cleanly without notices: {:?}",
        parsed_let.notices
    );
    assert!(
        parsed_let.symbols.refs.len() >= 6,
        "expected symbol refs for \\let RHS and frozen stop/barrier alias invocations, got {:?}",
        parsed_let.symbols.refs
    );
    let tail_pos = let_src.rfind("t_{44}").unwrap();
    let _ = assert_edit_matches_cold(
        &parsed_let,
        &mut let_src,
        tail_pos..(tail_pos + 6),
        "t_{99}",
        &env,
        &mut cache,
    );

    // 3. Codex #4874206908: Multi-token parameter delimiters (`\def\f#1ab{#1}\f{x}ab`, `\def\h#1->#2{#1+#2}\h u->v`):
    let mut delim_src =
        format!(r"\def\f#1ab{{#1}} \def\h#1->#2{{#1+#2}} \f{{x}}ab + \h u->v + {tail}");
    let parsed_delim = parse_full(
        &delim_src,
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    assert!(
        parsed_delim.notices.is_empty(),
        "multi-token delimited macro arguments must match cleanly: {:?}",
        parsed_delim.notices
    );
    let expected_delim = parse_full(
        &format!("x + u+v + {tail}"),
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    // Check lowered items match `x + u + v + ...` semantically (`Sym('x')` followed by `+`, `u`, `+`, `v`):
    if let (
        SemanticKind::Row {
            items: got_items, ..
        },
        SemanticKind::Row {
            items: exp_items, ..
        },
    ) = (
        &parsed_delim.program.root.kind,
        &expected_delim.program.root.kind,
    ) {
        assert_eq!(got_items.len(), exp_items.len());
        for (ga, ea) in got_items.iter().zip(exp_items.iter()) {
            assert_eq!(ga.node.kind, ea.node.kind);
        }
    } else {
        panic!("expected root Row");
    }
    let delim_tail = delim_src.rfind("t_{44}").unwrap();
    let _ = assert_edit_matches_cold(
        &parsed_delim,
        &mut delim_src,
        delim_tail..(delim_tail + 6),
        "ab",
        &env,
        &mut cache,
    );

    // 4. Codex #4874206918: `seed_cache_with_pure_root_leaves` linear $O(N)$ scaling on a large
    //    multi-hundred-leaf plain formula (4,000 terms -> ~500 leaves, 8,000 items):
    let mut big_cache = ParseCache::new(952);
    let big_plain: String = (0..4000)
        .map(|i| format!("x_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");
    let parsed_big = parse_full(
        &big_plain,
        &MOCK_REGISTRY,
        &env,
        &mut big_cache,
        MathLevel::Disp,
    );
    assert!(parsed_big.notices.is_empty());
    assert!(
        big_cache.len() >= 200,
        "expected linear root leaf cache seeding across hundreds of leaves, got {}",
        big_cache.len()
    );
}

#[test]
fn claude_round2_reproducers_and_differential_fuzz() {
    let env = mock_env();
    let mut cache = ParseCache::new(977);
    let filler: String = (0..40)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    // Case 1 (`Claude #4874302301`): `{\def\k{z} } + filler` -> delete `7..11` (`"{z} "`):
    let mut src1 = format!(r"{{\def\k{{z}} }} + {filler}");
    let p1 = parse_full(&src1, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let _ = assert_edit_matches_cold(&p1, &mut src1, 7..11, "", &env, &mut cache);

    // Case 2 (`Claude #4874302301`): `{a}' + filler + +\sum` -> replace `53..56` (`"+ a"`) with `\let\q=\alpha `:
    let mut src2 = format!(r"{{a}}' + {filler} + +\sum");
    let p2 = parse_full(&src2, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    let _ = assert_edit_matches_cold(&p2, &mut src2, 53..56, r"\let\q=\alpha ", &env, &mut cache);

    // Case 3 (`Claude #4874302301`): Claude's generator with 40/60 `a_{i}` filler sandwiched between
    // random tokens (`\def\k{z}`, `\gdef\k{w}`, `\k`, `\let\q=\alpha `, `\q`, `\limits`, `^`, `_`, `'`,
    // `\Ax{p}`, `\verb|{|`, `\undefined `) and random 0..=5 byte deletions + 1 random token insertion:
    struct SplitMix64(u64);
    impl SplitMix64 {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
        fn pick<'a>(&mut self, slice: &'a [&'a str]) -> &'a str {
            slice[(self.next() as usize) % slice.len()]
        }
        fn range(&mut self, upper: usize) -> usize {
            if upper == 0 {
                0
            } else {
                (self.next() as usize) % upper
            }
        }
    }

    const CLAUDE_TOKS: &[&str] = &[
        r"\def\k{z}",
        r"\gdef\k{w}",
        r"\k",
        r"\let\q=\alpha ",
        r"\q",
        r"\limits",
        "^",
        "_",
        "'",
        r"\Ax{p}",
        r"\verb|{|",
        r"\undefined ",
        "{",
        "}",
        " ",
    ];
    let filler60: String = (0..60)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    let mut rng = SplitMix64(0xC1A0_DE74_2026_0002);
    let mut shared_cache = ParseCache::new(7777);
    for traj in 0..300usize {
        let mut local_cache = ParseCache::new(3000 + traj as u64);
        let active_cache: &mut ParseCache = if traj % 2 == 0 {
            &mut shared_cache
        } else {
            &mut local_cache
        };
        let mid_fill = if traj % 2 == 0 { &filler } else { &filler60 };
        let mut model = String::with_capacity(640);
        for _ in 0..(1 + rng.range(5)) {
            model.push_str(rng.pick(CLAUDE_TOKS));
        }
        model.push_str(" + ");
        model.push_str(mid_fill);
        model.push_str(" + ");
        for _ in 0..(1 + rng.range(5)) {
            model.push_str(rng.pick(CLAUDE_TOKS));
        }

        let mut cur = parse_full(&model, &MOCK_REGISTRY, &env, active_cache, MathLevel::Disp);
        for _step in 0..20usize {
            let mut s = rng.range(model.len() + 1);
            while s > 0 && !model.is_char_boundary(s) {
                s -= 1;
            }
            let max_del = rng.range(6);
            let mut e = (s + max_del).min(model.len());
            while e < model.len() && !model.is_char_boundary(e) {
                e += 1;
            }
            let ins = rng.pick(CLAUDE_TOKS);
            cur = assert_edit_matches_cold(&cur, &mut model, s..e, ins, &env, active_cache);
        }
    }

    // Mandatory math-field macro expansion (`tex.web` §1125 `scan_math`): `\def\k{z} a_\k` -> `a_z`
    // and `\def\k{{x+y}} a_\k` -> `a_{x+y}`:
    let f_sub_mac = parse_full(
        r"\def\k{z} a_\k",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let f_sub_exp = parse_full("a_z", &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
    if let (SemanticKind::Row { items: got_sm, .. }, SemanticKind::Row { items: exp_sm, .. }) =
        (&f_sub_mac.program.root.kind, &f_sub_exp.program.root.kind)
    {
        assert_eq!(got_sm.len(), 1);
        assert!(matches!(got_sm[0].node.kind, SemanticKind::Scripts { .. }));
        assert_eq!(
            matches!(
                got_sm[0].node.kind,
                SemanticKind::Scripts { sub: Some(_), .. }
            ),
            matches!(
                exp_sm[0].node.kind,
                SemanticKind::Scripts { sub: Some(_), .. }
            )
        );
    }

    // `Claude #4874302324`:
    // 1. Value-type snapshot isolation (`INV-9`): `env_at_first_error` and cloned `BindingEnv`
    //    share zero mutable interner/epoch state with subsequent parses or edits!
    let err_parsed = parse_full(
        r"\def\snap{1} \unknownFirst \def\afterErr{2}",
        &MOCK_REGISTRY,
        &env,
        &mut cache,
        MathLevel::Disp,
    );
    let frozen_snap = err_parsed
        .env_at_first_error
        .clone()
        .expect("expected env_at_first_error snapshot");
    let frozen_interner_len = frozen_snap.interner_len();
    let frozen_witness = frozen_snap.state_witness128();

    // 2. Bounded interner memory across a 1,000-step long-lived editing session typing transient
    //    intermediate names (`\t_0`, `\t_1`, ..., `\begin{half_i}`) while keeping `\gdef\keep{x}` live
    //    and reusing a single `ParseCache`:
    let mut session_cache = ParseCache::new(8888);
    let init_keep = parse_full(
        &format!(r"\gdef\keep{{x}} + {filler}"),
        &MOCK_REGISTRY,
        &frozen_snap,
        &mut session_cache,
        MathLevel::Disp,
    );
    let mut session_env = init_keep.env_after_recovered;
    for i in 0..1000usize {
        let transient_formula = format!(r"\transientCmd{i} + \keep + {filler}");
        let step_parsed = parse_full(
            &transient_formula,
            &MOCK_REGISTRY,
            &session_env,
            &mut session_cache,
            MathLevel::Disp,
        );
        session_env = step_parsed.env_after_recovered;
    }
    // `frozen_snap` was NEVER mutated through interior mutability:
    assert_eq!(frozen_snap.interner_len(), frozen_interner_len);
    assert_eq!(frozen_snap.state_witness128(), frozen_witness);
    assert!(frozen_snap.lookup_symbol("transientCmd0").is_none());

    // `session_env` compacted dead `\transientCmd*` symbols, staying strictly bounded!
    assert!(
        session_env.interner_len() <= 80,
        "expected compact_interner_if_needed to bound interner size (<= 80), got {}",
        session_env.interner_len()
    );
    // Live `\keep` binding and `ParseCache` reuse still work seamlessly after multiple compactions:
    let mut post_compact_src = format!(r"\keep + {filler} + q_0");
    let pc0 = parse_full(
        &post_compact_src,
        &MOCK_REGISTRY,
        &session_env,
        &mut session_cache,
        MathLevel::Disp,
    );
    assert!(pc0.notices.is_empty());
    let q0_pos = post_compact_src.rfind("q_0").unwrap();
    let pc1 = assert_edit_matches_cold(
        &pc0,
        &mut post_compact_src,
        q0_pos..(q0_pos + 3),
        "q_1",
        &session_env,
        &mut session_cache,
    );
    assert!(pc1.stats.ir_reused >= 30);
}

#[test]
fn round3_claude_and_codex_reproducers_and_60k_chained_differential_fuzz() {
    let base_env = mock_env();
    let mut cache = ParseCache::new(9801);

    // ──────────────────────────────────────────────────────────────────────────
    // 1. Claude #4875408168: Bidirectional lexical & optional-follower seam coalescing
    //    across pre-existing `SyntaxChunk` leaf boundaries (`\q` + `t` -> `\qt`,
    //    solitary `\` + char, `%` comment without `\n`, `%..\r` + `\n`, whitespace,
    //    `$` + `$`, complete middle-chunk deletion, and `\opt` + `[z]`).
    // ──────────────────────────────────────────────────────────────────────────
    let prefix35: String = (0..18).map(|i| format!("p_{i}+")).collect();
    let suffix35: String = (0..18).map(|i| format!("+s_{i}")).collect();

    // (a) Exact Claude #4875408168 pattern across a forced leaf boundary right between `q` and `t`:
    //     Insert `"t(f\\k{w\\k}g"` via an earlier edit so `"t(..."` starts a retained right leaf,
    //     then delete `"e\\"` two bytes before the seam so `\\q` + `t` becomes `\qt`!
    {
        let mut model = format!(
            "{prefix35}{{a\\Disp}}q=\\alpha \\ve\\\\sqrt\\verb|{{|oort{{x}}rb\\\\def\\k{{z}}ght)|'de\\\\qX{suffix35}"
        );
        let p0 = parse_full(
            &model,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        let x_pos = model.find("\\\\qX").unwrap() + 3;
        let p1 = assert_edit_matches_cold(
            &p0,
            &mut model,
            x_pos..(x_pos + 1),
            r"t(f\k{w\k}g",
            &base_env,
            &mut cache,
        );
        let del_pos = model.find("e\\\\qt").unwrap();
        let p2 = assert_edit_matches_cold(
            &p1,
            &mut model,
            del_pos..(del_pos + 2),
            "",
            &base_env,
            &mut cache,
        );
        assert!(
            p2.notices
                .iter()
                .any(|n| n.reason.contains(r"\qt") && n.span.len == 3),
            "expected coalesced UndefinedControlSequence for `\\qt` (len 3), got {:?}",
            p2.notices
        );
    }

    // (b) Direct multi-leaf seam matrix: force Leaf 0 to end right before `right_head` and test
    //     every `AtomScanner` multi-byte token seam (`ControlWord`, solitary `\`, `Comment`,
    //     `CRLF` comment, `Whitespace`, `$$`) plus complete middle-leaf deletion!
    for (left_tail, del_suffix_len, ins, right_head) in [
        ("de\\\\q", 0usize, "", "t+y"), // delete "e\" via custom range below
        ("abc", 1, "\\", "t+y"),        // solitary `\` + `t` -> `\t`
        ("abc", 1, "\\", "{+y"),        // solitary `\` + `{` -> `\{`
        ("abc", 1, "%rem", "t+y\nz"),   // unclosed `%` comment swallows into right leaf up to `\n`
        ("abc", 1, "%rem\r", "\nz"),    // `%..\r` + `\n` CRLF comment seam
        ("abc ", 0, " ", "  y"),        // contiguous whitespace coalescing
        ("abc", 1, "$", "$y"),          // `$` + `$` -> `DoubleDollar`
    ] {
        // Choose exact prefix items so Leaf 0 (`MAX_CHUNK_FANOUT = 32` children) flushes right
        // after `left_tail` and Leaf 1 starts immediately with `right_head`!
        let mut model = format!("{prefix35}{left_tail}{right_head}{suffix35}");
        let p0 = parse_full(
            &model,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        let seam = prefix35.len() + left_tail.len();
        let del_range = if left_tail == "de\\\\q" {
            let d = prefix35.len() + 1; // "e\\" inside "de\\q"
            d..(d + 2)
        } else {
            (seam - del_suffix_len)..seam
        };
        let _ = assert_edit_matches_cold(&p0, &mut model, del_range, ins, &base_env, &mut cache);
    }

    // (c) Complete middle-chunk deletion (`0`-byte dirty window) coalescing `\q` (end of `left_tree`)
    //     with `t` (start of `right_tree`), and `x` (end of `left_tree`) with `^2` (`right_tree`):
    {
        let mid_chunk: String = (0..34).map(|i| format!("m_{i}+")).collect();
        let mut model1 = format!("{prefix35}\\q{mid_chunk}t{suffix35}");
        let p0 = parse_full(
            &model1,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        let m_start = prefix35.len() + 2;
        let _ = assert_edit_matches_cold(
            &p0,
            &mut model1,
            m_start..(m_start + mid_chunk.len()),
            "",
            &base_env,
            &mut cache,
        );

        let mut model2 = format!("{prefix35}x{mid_chunk}^2{suffix35}");
        let q0 = parse_full(
            &model2,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        let x_end = prefix35.len() + 1;
        let _ = assert_edit_matches_cold(
            &q0,
            &mut model2,
            x_end..(x_end + mid_chunk.len()),
            "",
            &base_env,
            &mut cache,
        );
    }

    // (d) Optional `[...]` follower across right seam (`\opt` at end of dirty window + `[z]` in `right_tree`):
    {
        let mut opt_env = base_env.clone();
        let sym_opt = opt_env.intern_symbol("opt");
        let opt_body: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
        let opt_def_toks: Arc<[VirtualAtom]> = Arc::from([VirtualAtom::plain(
            LexAtomKind::CharTok,
            "d",
            RelSpan::new(0, 1),
        )]);
        let opt_witness = UserControlSeqDef::compute_witness(
            "opt",
            false,
            None,
            1,
            Some(&opt_def_toks),
            None,
            &opt_body,
        );
        let mut dummy_delta = crate::parse::ChunkEnvDelta::default();
        opt_env.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_opt,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_opt,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 1,
                opt_default: Some(opt_def_toks),
                leading_prefix: None,
                param_delimiters: None,
                body: opt_body,
                shape: MacroShapeSummary {
                    has_opt_arg: true,
                    ..MacroShapeSummary::default()
                },
                witness_hash128: opt_witness,
            })),
            true,
            &mut dummy_delta,
        );

        let mut opt_model = format!("{prefix35}de\\\\opt[z]{suffix35}");
        let op0 = parse_full(
            &opt_model,
            &MOCK_REGISTRY,
            &opt_env,
            &mut cache,
            MathLevel::Disp,
        );
        let del_pos = opt_model.find("e\\\\opt").unwrap();
        let _ = assert_edit_matches_cold(
            &op0,
            &mut opt_model,
            del_pos..(del_pos + 2),
            "",
            &opt_env,
            &mut cache,
        );
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 2. Codex #4875411264: Charge retained macro expansions before accepting a root splice!
    // ──────────────────────────────────────────────────────────────────────────
    let env_with_m = parse_full(
        r"\gdef\m{x}",
        &MOCK_REGISTRY,
        &base_env,
        &mut cache,
        MathLevel::Disp,
    )
    .env_after_recovered;
    {
        let mut m_cache = ParseCache::new(9802);
        let thousand_m: String = (0..1000).map(|_| r"\m ").collect();
        let p_1000 = parse_full(
            &thousand_m,
            &MOCK_REGISTRY,
            &env_with_m,
            &mut m_cache,
            MathLevel::Disp,
        );
        assert!(
            p_1000.notices.is_empty(),
            "1,000 \\m expansions should succeed cleanly, got {:?}",
            p_1000.notices
        );
        assert_eq!(p_1000.syntax_root.chunks.summary.expansions, 1000);

        // Append 1,001st `\m` at tail (retained `left_tree` = ~968..1000 expansions):
        let mut tail_src = thousand_m.clone();
        let tail_len = tail_src.len();
        let p_tail = assert_edit_matches_cold(
            &p_1000,
            &mut tail_src,
            tail_len..tail_len,
            r"\m ",
            &env_with_m,
            &mut m_cache,
        );
        assert!(
            !p_tail.notices.is_empty(),
            "1,001st \\m at tail must report macro-budget error"
        );
        assert_eq!(p_tail.notices[0].code, ErrorId::MAX_MACRO_SUB_1.0);
        assert_eq!(
            p_tail.notices[0].reason,
            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?"
        );

        // Verify `ErrorId::MAX_MACRO_SUB_2` ("MaxMacroSub2") for environment substitution budget exceeded (`Claude #4875427623`):
        assert_eq!(ErrorId::MAX_MACRO_SUB_1.0, "MaxMacroSub1");
        assert_eq!(ErrorId::MAX_MACRO_SUB_2.0, "MaxMacroSub2");
        {
            static REC_ENV_ELEM: ElementSpec = ElementSpec {
                id: ElementId(91),
                debug_name: "rec_env_splice",
                package: PKG_BASE,
                triggers: &[TriggerPattern::ControlSeq("recenv")],
                active_modes: ModeMask::MATH,
                role: ElementRole::Atom,
                algebra: ElementAlgebra {
                    mutates_env: true,
                    ..PURE_ALG
                },
                slots: &[],
                doc: default_doc("recursive env splice mock"),
                dispatch: ElementDispatch::Sync(|host, _site| {
                    let sp = host.eat_atom(RoleTag::CMD, SemTokClass::BuiltinCommand);
                    let frame = crate::parse::core::SpliceFrame::from_virtual_atoms(
                        Arc::from([VirtualAtom::plain(LexAtomKind::ControlWord, r"\recenv", sp)]),
                        sp,
                        None,
                    );
                    let _ = host.push_env_splice(frame, Some(r"\recenv"));
                    None
                }),
                finalize_split: None,
                lsp: ElementLspHooks::NONE,
            };
            static REC_ENV_PKGS: &[PackageSpec] = &[PackageSpec {
                id: PKG_BASE,
                name: "base",
                default_priority: 5,
                dependencies: &[],
                elements: &[&REC_ENV_ELEM],
            }];
            static REC_ENV_REG: ElementRegistry = ElementRegistry::new(REC_ENV_PKGS);
            let mut env_cache = ParseCache::new(9899);
            let f_env_sub = parse_full(
                r"\recenv",
                &REC_ENV_REG,
                &base_env,
                &mut env_cache,
                MathLevel::Disp,
            );
            assert_eq!(f_env_sub.notices.len(), 1);
            assert_eq!(f_env_sub.notices[0].code, "MaxMacroSub2");
            assert_eq!(
                f_env_sub.notices[0].reason,
                "MathJax maximum substitution count exceeded; is there a recursive latex environment?"
            );
        }

        // Insert 1,001st `\m` at head (retained `right_tree` = ~968..1000 expansions):
        let mut head_src = thousand_m.clone();
        let p_head = assert_edit_matches_cold(
            &p_1000,
            &mut head_src,
            0..0,
            r"\m ",
            &env_with_m,
            &mut m_cache,
        );
        assert!(
            !p_head.notices.is_empty(),
            "1,001st \\m at head must report macro-budget error"
        );

        // Insert 1,001st `\m` in the middle (retained `left_tree` + `mid` + retained `right_tree` > 1,000):
        let mut mid_src = thousand_m;
        let mid_off = 500 * 3;
        let p_mid = assert_edit_matches_cold(
            &p_1000,
            &mut mid_src,
            mid_off..mid_off,
            r"\m ",
            &env_with_m,
            &mut m_cache,
        );
        assert!(
            !p_mid.notices.is_empty(),
            "1,001st \\m in middle must report macro-budget error"
        );
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 3. Codex #4875411281: Preserve formula-wide buffer size when parsing bounded slices,
    //    probing `ParseCache`, and validating retained `left_tree` splices!
    // ──────────────────────────────────────────────────────────────────────────
    {
        let mut buf_cache = ParseCache::new(9803);
        let ordinary_chunks: String = (0..45)
            .map(|i| format!("t_{{{i}}}"))
            .collect::<Vec<_>>()
            .join(" + ");
        let long_suffix: String = " + x".repeat(1550); // 6,200 bytes > 5,120-byte max_buffer!

        // (a) `\def\a{x}\a` + ordinary chunks (`rewalk_root_with_chunk_cache` + `ParseCache` + `parse_and_memoize_slice`):
        let mut src_def = format!(r"\def\a{{x}}\a + {ordinary_chunks} + z_0");
        let b0 = parse_full(
            &src_def,
            &MOCK_REGISTRY,
            &base_env,
            &mut buf_cache,
            MathLevel::Disp,
        );
        assert!(b0.notices.is_empty());
        // Warm `ParseCache` for Leaf 0 (`\def\a{x}\a + ...`) via a small tail edit first:
        let z0 = src_def.rfind("z_0").unwrap();
        let b1 = assert_edit_matches_cold(
            &b0,
            &mut src_def,
            z0..(z0 + 3),
            "z_1",
            &base_env,
            &mut buf_cache,
        );
        // Now append 6,200 bytes at the tail — must NOT accept cached Leaf 0 OR short bounded slice!
        let end1 = src_def.len();
        let b2 = assert_edit_matches_cold(
            &b1,
            &mut src_def,
            end1..end1,
            &long_suffix,
            &base_env,
            &mut buf_cache,
        );
        assert!(
            !b2.notices.is_empty(),
            "appending 6,200 bytes after \\def\\a{{x}}\\a must trigger 5,120-byte buffer-budget error"
        );
        // Deleting the 6,200-byte suffix must recover cleanly back to 0 notices:
        let end2 = src_def.len();
        let b3 =
            assert_edit_matches_cold(&b2, &mut src_def, end1..end2, "", &base_env, &mut buf_cache);
        assert!(b3.notices.is_empty());

        // (b) Pure `\m` from `env_in` + ordinary chunks (`splice_root_window` retained `left_tree` check):
        let mut src_pure_m = format!(r"\m + {ordinary_chunks}");
        let pm0 = parse_full(
            &src_pure_m,
            &MOCK_REGISTRY,
            &env_with_m,
            &mut buf_cache,
            MathLevel::Disp,
        );
        assert!(pm0.notices.is_empty());
        let pm_end = src_pure_m.len();
        let pm1 = assert_edit_matches_cold(
            &pm0,
            &mut src_pure_m,
            pm_end..pm_end,
            &long_suffix,
            &env_with_m,
            &mut buf_cache,
        );
        assert!(
            !pm1.notices.is_empty(),
            "appending 6,200 bytes after pure \\m must trigger 5,120-byte buffer-budget error"
        );

        // (c) Zero-byte `\def\empty{}\empty` expansion (`expansions == 1, peak_splice_buffer == 0` at leaf end):
        let mut src_empty = format!(r"\def\empty{{}}\empty + {ordinary_chunks}");
        let pe0 = parse_full(
            &src_empty,
            &MOCK_REGISTRY,
            &base_env,
            &mut buf_cache,
            MathLevel::Disp,
        );
        assert!(pe0.notices.is_empty());
        let pe_end = src_empty.len();
        let pe1 = assert_edit_matches_cold(
            &pe0,
            &mut src_empty,
            pe_end..pe_end,
            &long_suffix,
            &base_env,
            &mut buf_cache,
        );
        assert!(
            !pe1.notices.is_empty(),
            "appending 6,200 bytes after zero-byte \\empty macro must also trigger buffer-budget error"
        );

        // (d) Recursive top-level macro (`\gdef\\\{w}rb|{|\\\ r x{p}}\\Dia`) hitting `max_buffer`
        //     with >600 active virtual `SpliceFrame`s inside `parse_and_memoize_slice` must keep
        //     draining all active splices identically to `run_sequence_loop`:
        let mut rec_src = r"\\o\gdef\k{w}rb|{|\\\ r x{p}}\\Dia".to_owned();
        let rec0 = parse_full(
            &rec_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut buf_cache,
            MathLevel::Disp,
        );
        let _ =
            assert_edit_matches_cold(&rec0, &mut rec_src, 9..10, r"\\", &base_env, &mut buf_cache);
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 4. 2,000 x 30 = 60,000 multi-step chained differential fuzz steps using Claude's
    //    LCG (`x = x*6364136223846793005 + 1442695040888963407`, `x >> 33`, `NTOK = 4`,
    //    `STEPS = 30`, seeds `0..2000` including `seed = 1743`):
    // ──────────────────────────────────────────────────────────────────────────
    struct ClaudeLcg(u64);
    impl ClaudeLcg {
        #[inline]
        fn next_u32(&mut self) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize
        }
        #[inline]
        fn range(&mut self, upper: usize) -> usize {
            if upper == 0 {
                0
            } else {
                self.next_u32() % upper
            }
        }
        #[inline]
        fn pick<'a>(&mut self, slice: &'a [&'a str]) -> &'a str {
            slice[self.next_u32() % slice.len()]
        }
    }

    const DENSE_TOKS: &[&str] = &[
        "a",
        "x",
        "+",
        "=",
        "^",
        "_",
        "'",
        "{",
        "}",
        "[3]",
        " ",
        r"\\",
        r"\alpha ",
        r"\Disp",
        r"\sqrt",
        r"\frac{a}{b}",
        r"\left(",
        r"\right)",
        r"\middle|",
        r"\over ",
        r"\limits",
        r"\rm ",
        r"\color{red}",
        r"\verb|{|",
        r"\def\k{z}",
        r"\gdef\k{w}",
        r"\k",
        r"\let\q=\alpha ",
        r"\q",
        r"\Ax{p}",
        r"\undefined ",
        "%c\n",
        "%c\r",
        "$",
    ];

    let mut shared_lcg_cache = ParseCache::new(9900);
    for seed in 0..2_000u64 {
        let mut rng = ClaudeLcg(seed);
        if seed % 200 == 0 {
            shared_lcg_cache.clear();
        }
        let mut model = String::with_capacity(256);
        for _ in 0..4 {
            model.push_str(rng.pick(DENSE_TOKS));
        }
        let mut cur = parse_full(
            &model,
            &MOCK_REGISTRY,
            &base_env,
            &mut shared_lcg_cache,
            MathLevel::Disp,
        );
        for _step in 0..30 {
            let mut s = rng.range(model.len() + 1);
            while s > 0 && !model.is_char_boundary(s) {
                s -= 1;
            }
            let del_len = rng.range(8);
            let mut e = (s + del_len).min(model.len());
            while e < model.len() && !model.is_char_boundary(e) {
                e += 1;
            }
            let ins = if rng.range(4) == 0 {
                ""
            } else {
                rng.pick(DENSE_TOKS)
            };
            cur = assert_edit_matches_cold(
                &cur,
                &mut model,
                s..e,
                ins,
                &base_env,
                &mut shared_lcg_cache,
            );
        }
    }
}

#[test]
fn codex_round4_incoming_env_splice_opt_delim_witness_and_pkg_precedence_cache() {
    let base_env = mock_env();
    let mut cache = ParseCache::new(9950);
    let ordinary_chunks: String = (0..45)
        .map(|i| format!("t_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    // ──────────────────────────────────────────────────────────────────────────
    // 1. Codex #4876095537: `edit_parsed_formula` with an updated incoming `env_in`
    //    (`\m = x` -> `\m = y`) must NOT retain stale `win.left_tree` semantics via
    //    `splice_root_window`; it must route through `rewalk_root_with_chunk_cache`,
    //    re-evaluating `\m -> y` while still reusing unaffected ordinary chunks!
    // ──────────────────────────────────────────────────────────────────────────
    {
        let env_m_x = parse_full(
            r"\gdef\m{x}",
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        )
        .env_after_recovered;
        let env_m_y = parse_full(
            r"\gdef\m{y}",
            &MOCK_REGISTRY,
            &env_m_x,
            &mut cache,
            MathLevel::Disp,
        )
        .env_after_recovered;
        assert_ne!(env_m_x.state_witness128(), env_m_y.state_witness128());

        let mut src = format!(r"\m + {ordinary_chunks} + z_0");
        let prev_under_x = parse_full(&src, &MOCK_REGISTRY, &env_m_x, &mut cache, MathLevel::Disp);
        let z0 = src.rfind("z_0").unwrap();
        let updated_under_y = assert_edit_matches_cold(
            &prev_under_x,
            &mut src,
            z0..(z0 + 3),
            "z_1",
            &env_m_y,
            &mut cache,
        );
        assert!(
            updated_under_y.stats.ir_reused >= 20,
            "expected unaffected ordinary leaves to still reuse ParseCache, got {:?}",
            updated_under_y.stats
        );
        // Subsequent edit under the same `env_m_y` returns to direct root-window splicing:
        let z1 = src.rfind("z_1").unwrap();
        let next_under_y = assert_edit_matches_cold(
            &updated_under_y,
            &mut src,
            z1..(z1 + 3),
            "z_2",
            &env_m_y,
            &mut cache,
        );
        assert!(next_under_y.stats.cst_reused >= 30);

        // Changing entry `MathLevel` (`Disp` -> `Inline`) must also invalidate retained root siblings:
        let mut disp_src = format!(r"\sum_0^n + {ordinary_chunks} + z_0");
        let prev_disp = parse_full(
            &disp_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        let dz0 = disp_src.rfind("z_0").unwrap();
        let inc_inline = edit_parsed_formula(
            &prev_disp,
            (dz0 as u32)..((dz0 + 3) as u32),
            "z_1",
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Inline,
        );
        disp_src.replace_range(dz0..(dz0 + 3), "z_1");
        let cold_inline = parse_full(
            &disp_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Inline,
        );
        assert_eq!(inc_inline.program.root, cold_inline.program.root);
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 2. Codex #4876095616: `UserControlSeqDef::compute_witness` must hash both
    //    `opt_default` tokens and `param_delimiters` sequences so changing only an
    //    optional default or delimiter invalidates `state_witness128()` and `ParseCache`!
    // ──────────────────────────────────────────────────────────────────────────
    {
        let make_opt_env = |mut env: BindingEnv, default_ch: &str| -> BindingEnv {
            let sym = env.intern_symbol("opt");
            let body: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
            let def_toks: Arc<[VirtualAtom]> = Arc::from([VirtualAtom::plain(
                LexAtomKind::CharTok,
                default_ch,
                RelSpan::new(0, 1),
            )]);
            let witness = UserControlSeqDef::compute_witness(
                "opt",
                false,
                None,
                1,
                Some(&def_toks),
                None,
                &body,
            );
            let mut delta = crate::parse::ChunkEnvDelta::default();
            env.set_binding(
                NamespaceId::CONTROL_SEQ,
                sym,
                BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                    name_sym: sym,
                    def_id: None,
                    is_undefined_tombstone: false,
                    is_unexpandable_token: false,
                    frozen_element: None,
                    arity: 1,
                    opt_default: Some(def_toks),
                    leading_prefix: None,
                    param_delimiters: None,
                    body,
                    shape: MacroShapeSummary {
                        has_opt_arg: true,
                        ..MacroShapeSummary::default()
                    },
                    witness_hash128: witness,
                })),
                true,
                &mut delta,
            );
            env
        };

        let mut opt_cache = ParseCache::new(9951);
        let env_opt_a = make_opt_env(base_env.clone(), "a");
        let env_opt_b = make_opt_env(env_opt_a.clone(), "b");
        assert_ne!(
            env_opt_a.state_witness128(),
            env_opt_b.state_witness128(),
            "changing only optional default `a` -> `b` must change BindingEnv::state_witness128()"
        );

        let mut opt_src = format!(r"{{\opt}} + {ordinary_chunks} + z_0");
        let oa0 = parse_full(
            &opt_src,
            &MOCK_REGISTRY,
            &env_opt_a,
            &mut opt_cache,
            MathLevel::Disp,
        );
        // Warm `ParseCache` for Leaf 0 (`{\opt} + ...`) under `env_opt_a`:
        let z0 = opt_src.rfind("z_0").unwrap();
        let oa1 = assert_edit_matches_cold(
            &oa0,
            &mut opt_src,
            z0..(z0 + 3),
            "z_1",
            &env_opt_a,
            &mut opt_cache,
        );
        // Now edit under `env_opt_b` reusing the SAME `opt_cache` — Leaf 0 must NOT replay stale `"a"`!
        let z1 = opt_src.rfind("z_1").unwrap();
        let _ = assert_edit_matches_cold(
            &oa1,
            &mut opt_src,
            z1..(z1 + 3),
            "z_2",
            &env_opt_b,
            &mut opt_cache,
        );

        // Also verify `param_delimiters` (`->` vs `=>` with identical arity & body) change `compute_witness`:
        let d_body: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
        let delims_1: [Arc<str>; 1] = [Arc::from("->")];
        let delims_2: [Arc<str>; 1] = [Arc::from("=>")];
        let w_d1 =
            UserControlSeqDef::compute_witness("d", false, None, 1, None, Some(&delims_1), &d_body);
        let w_d2 =
            UserControlSeqDef::compute_witness("d", false, None, 1, None, Some(&delims_2), &d_body);
        assert_ne!(w_d1, w_d2);
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 3. Codex #4876095636: Package resolution precedence changes (with identical
    //    `owner_id` and identical `active_pkgs` bitmask!) must NOT match or promote
    //    `ParseCache` entries cached under the previous precedence order!
    // ──────────────────────────────────────────────────────────────────────────
    {
        static OVERRIDE_ALPHA2: ElementSpec = ElementSpec {
            id: ElementId(92),
            debug_name: "override_alpha_round4",
            package: PKG_EXT,
            triggers: &[TriggerPattern::ControlSeq("alpha")],
            active_modes: ModeMask::MATH,
            role: ElementRole::Atom,
            algebra: PURE_ALG,
            slots: &[],
            doc: default_doc("override \\alpha -> A"),
            dispatch: ElementDispatch::FastSymbol {
                ch: 'A',
                class: SemAtomClass::Ord,
                sym_kind: SymKind::Letter,
            },
            finalize_split: None,
            lsp: ElementLspHooks::NONE,
        };
        static PRIO_PKGS: &[PackageSpec] = &[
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
                elements: &[&OVERRIDE_ALPHA2],
            },
        ];
        static PRIO_REG: ElementRegistry = ElementRegistry::new(PRIO_PKGS);

        // Both environments share `owner_id = 77` and have the EXACT SAME `active_pkgs` bitmask
        // (`PKG_BASE | PKG_EXT`), differing ONLY in precedence (`[BASE, EXT]` vs `[EXT, BASE]`)!
        let env_base_wins = BindingEnv::with_packages(
            77,
            &[(PKG_BASE, 5), (PKG_EXT, 5)],
            &[],
            crate::parse::element::PkgMask::EMPTY,
        );
        let env_ext_wins = BindingEnv::with_packages(
            77,
            &[(PKG_BASE, 5)],
            &[PKG_EXT],
            crate::parse::element::PkgMask::EMPTY,
        );
        assert_eq!(env_base_wins.active_pkgs(), env_ext_wins.active_pkgs());
        assert_ne!(env_base_wins.pkg_hash128(), env_ext_wins.pkg_hash128());

        let mut prio_cache = ParseCache::new(9952);
        let mut prio_src = format!(r"\alpha + {ordinary_chunks} + z_0");
        let pb0 = parse_full(
            &prio_src,
            &PRIO_REG,
            &env_base_wins,
            &mut prio_cache,
            MathLevel::Disp,
        );
        // Warm `ParseCache` for Leaf 0 (`\alpha + ...` -> `'α'`) via a tail edit under `env_base_wins`:
        let z0 = prio_src.rfind("z_0").unwrap();
        let pb1 = edit_parsed_formula(
            &pb0,
            (z0 as u32)..((z0 + 3) as u32),
            "z_1",
            &PRIO_REG,
            &env_base_wins,
            &mut prio_cache,
            MathLevel::Disp,
        );
        prio_src.replace_range(z0..(z0 + 3), "z_1");

        // Now edit under `env_ext_wins` reusing the SAME `prio_cache` — Leaf 0 MUST re-resolve `\alpha -> 'A'`!
        let z1 = prio_src.rfind("z_1").unwrap();
        let pe_inc = edit_parsed_formula(
            &pb1,
            (z1 as u32)..((z1 + 3) as u32),
            "z_2",
            &PRIO_REG,
            &env_ext_wins,
            &mut prio_cache,
            MathLevel::Disp,
        );
        prio_src.replace_range(z1..(z1 + 3), "z_2");
        let mut cold_prio_cache = ParseCache::new(9953);
        let pe_cold = parse_full(
            &prio_src,
            &PRIO_REG,
            &env_ext_wins,
            &mut cold_prio_cache,
            MathLevel::Disp,
        );
        assert_eq!(pe_inc.program.root, pe_cold.program.root);
        if let SemanticKind::Row { items, .. } = &pe_inc.program.root.kind {
            assert!(
                matches!(items[0].node.kind, SemanticKind::Sym { raw_ch: 'A', .. }),
                "expected PKG_EXT precedence override `A`, got {:?}",
                items[0].node.kind
            );
        } else {
            panic!("expected root Row");
        }
    }
}

#[test]
fn codex_round5_opt_bracket_braced_group_macro_raw_arg_and_linear_env_delta() {
    let base_env = mock_env();
    let filler = (0..40)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    // 1. Codex #4876272169: `\sqrt[{3}]{x}` and nested braced/bracketed/macro constructs inside `[...]`:
    {
        let bracket_cases = [
            r"\sqrt[{3}]{x}",
            r"\sqrt[{{3 + 1}}]{x}",
            r"\sqrt[{a]b}]{x}",
            r"\sqrt[{a[b}]{x}",
            r"\sqrt[a[b]{x}",
            r"\sqrt[[0,1)]{x}",
            r"\sqrt[[a]]{x}",
            r"\sqrt[\left[ a \right]]{x}",
            r"\sqrt[\frac{1}{2}]{x + 1}",
            r"\def\deg{{3}}\sqrt[\deg]{x}",
        ];
        for src in bracket_cases {
            let mut b_env = base_env.clone();
            let batch = parse_strict_via_full(src, &MOCK_REGISTRY, &mut b_env, MathLevel::Disp)
                .unwrap_or_else(|e| {
                    panic!("expected `{src}` to succeed in parse_strict_via_full, got {e:?}")
                });
            let mut cache = ParseCache::new(10501);
            let full = parse_full(src, &MOCK_REGISTRY, &base_env, &mut cache, MathLevel::Disp);
            assert!(
                full.notices.is_empty(),
                "expected zero notices on `{src}`, got {:?}",
                full.notices
            );
            assert_eq!(full.syntax_root.byte_len, src.len() as u32);
            assert_eq!(
                batch.root, full.program.root,
                "batch vs full mismatch on `{src}`"
            );
        }

        // Incremental edits inside and around `\sqrt[{3}]{x}`:
        let mut cache = ParseCache::new(10502);
        let mut src = format!(r"\sqrt[{{3}}]{{x}} + {filler}");
        let mut cur = parse_full(&src, &MOCK_REGISTRY, &base_env, &mut cache, MathLevel::Disp);
        assert!(cur.notices.is_empty());
        let deg_pos = src.find("{3}").unwrap();
        cur = assert_edit_matches_cold(
            &cur,
            &mut src,
            deg_pos..(deg_pos + 3),
            "{n]m}",
            &base_env,
            &mut cache,
        );
        assert!(cur.notices.is_empty());
        let tail_pos = src.rfind("a_{39}").unwrap();
        let _ = assert_edit_matches_cold(
            &cur,
            &mut src,
            tail_pos..(tail_pos + 6),
            "b_{39}",
            &base_env,
            &mut cache,
        );
    }

    // 2. Codex #4876272197: `BracedRawArg` (and `VerbDelimiter`) inside macro expansions:
    {
        fn collect_leaf_summary(node: &SemanticNode, out: &mut Vec<String>) {
            match &node.kind {
                SemanticKind::Row { items, .. } => {
                    for it in items.iter() {
                        collect_leaf_summary(&it.node, out);
                    }
                }
                other => out.push(format!("{other:?}")),
            }
        }

        // Direct Codex reproducer: `\def\red{\color{red}}\red x` vs `\color{red}x`
        let mut env_lit = base_env.clone();
        let lit_prog = parse_strict_via_full(
            r"\color{red}x",
            &MOCK_REGISTRY,
            &mut env_lit,
            MathLevel::Disp,
        )
        .expect("literal \\color{red}x must succeed");

        let macro_color_src = r"\def\red{\color{red}}\red x";
        let mut env_mac = base_env.clone();
        let mac_prog = parse_strict_via_full(
            macro_color_src,
            &MOCK_REGISTRY,
            &mut env_mac,
            MathLevel::Disp,
        )
        .expect("\\def\\red{\\color{red}}\\red x must succeed without MissingArgFor");

        let mut cache = ParseCache::new(10503);
        let mac_full = parse_full(
            macro_color_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(mac_full.notices.is_empty());
        assert_eq!(mac_full.syntax_root.byte_len, macro_color_src.len() as u32);
        assert_eq!(mac_prog.root, mac_full.program.root);

        let mut s_mac = Vec::new();
        let mut s_lit = Vec::new();
        collect_leaf_summary(&mac_prog.root, &mut s_mac);
        collect_leaf_summary(&lit_prog.root, &mut s_lit);
        assert_eq!(s_mac, s_lit);

        // Parameterized `\def\paint#1{\color{#1}}\paint{blue}x`, trailing trivia `\def\col{\color }\col{red}x`,
        // escaped `\}`, and macro-expanded `\verb|a+b|`:
        let extra_macro_raw_cases = [
            (r"\def\paint#1{\color{#1}}\paint{blue}x", r"\color{blue}x"),
            (r"\def\col{\color }\col{red}x", r"\color{red}x"),
            (r"\def\esc{\color{re\}d}}\esc x", r"\color{re\}d}x"),
            (r"\def\vb{\verb|a+b|}\vb", r"\verb|a+b|"),
            (r"\def\vbs{\verb*|a b|}\vbs", r"\verb*|a b|"),
        ];
        for (m_src, ref_src) in extra_macro_raw_cases {
            let mut e1 = base_env.clone();
            let mut e2 = base_env.clone();
            let p1 = parse_strict_via_full(m_src, &MOCK_REGISTRY, &mut e1, MathLevel::Disp)
                .unwrap_or_else(|e| panic!("expected `{m_src}` to succeed, got {e:?}"));
            let p2 = parse_strict_via_full(ref_src, &MOCK_REGISTRY, &mut e2, MathLevel::Disp)
                .unwrap_or_else(|e| panic!("expected `{ref_src}` to succeed, got {e:?}"));
            let f1 = parse_full(
                m_src,
                &MOCK_REGISTRY,
                &base_env,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                f1.notices.is_empty(),
                "unexpected notices on `{m_src}`: {:?}",
                f1.notices
            );
            assert_eq!(f1.syntax_root.byte_len, m_src.len() as u32);
            assert_eq!(p1.root, f1.program.root);
            let mut leaves1 = Vec::new();
            let mut leaves2 = Vec::new();
            collect_leaf_summary(&p1.root, &mut leaves1);
            collect_leaf_summary(&p2.root, &mut leaves2);
            assert_eq!(
                leaves1, leaves2,
                "semantic mismatch between `{m_src}` and `{ref_src}`"
            );
        }

        // Missing delimiter inside macro (`\def\bad{\color red}\bad x`) still reports `MissingArgFor`
        // identically across `parse_batch` and `parse_full` (`INV-2`):
        let bad_src = r"\def\bad{\color red}\bad x";
        let mut bad_env = base_env.clone();
        let bad_batch =
            parse_strict_via_full(bad_src, &MOCK_REGISTRY, &mut bad_env, MathLevel::Disp)
                .expect_err("expected MissingArgFor on `\\def\\bad{\\color red}\\bad x`");
        assert_eq!(bad_batch.0, ErrorId::MISSING_ARG_FOR);
        let bad_full = parse_full(
            bad_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert_eq!(bad_full.syntax_root.byte_len, bad_src.len() as u32);
        let (first_n, strict_off) = bad_full
            .first_strict_error()
            .expect("expected strict notice");
        assert_eq!(first_n.code, bad_batch.0.0);
        assert_eq!(strict_off, bad_batch.2);

        // Multi-chunk incremental invalidation when `\gdef\red{\color{red}}` changes to `\gdef\red{\color{blue}}`:
        let mut inc_src = format!(r"\gdef\red{{\color{{red}}}} + {filler} + \red x");
        let inc0 = parse_full(
            &inc_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(inc0.notices.is_empty());
        let red_lit = inc_src.find("{red}").unwrap();
        let inc1 = assert_edit_matches_cold(
            &inc0,
            &mut inc_src,
            red_lit..(red_lit + 5),
            "{blue}",
            &base_env,
            &mut cache,
        );
        assert!(inc1.notices.is_empty());
    }

    // 3. Codex #4876272210: $O(1)$ indexed `EnvDeltaMap` & `CompactReadSet` across many top-level
    //    definitions, local-to-global tombstone compaction, and probes:
    {
        // Verify tombstone compaction (`> 64` local `\def` superseded by `\gdef`) preserves exact
        // `EnvDeltaMap` equality, deterministic `iter_entries()`, and cache replay parity:
        let mut tomb_parts = Vec::new();
        for i in 0..80 {
            tomb_parts.push(format!(r"\def\t{i}{{a}}\gdef\t{i}{{{i}}}"));
        }
        let mut tomb_src = format!("{} + {filler} + \\t0 + \\t79", tomb_parts.join(" "));
        let mut cache = ParseCache::new(10504);
        let tomb_init = parse_full(
            &tomb_src,
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(tomb_init.notices.is_empty());
        let tail_t = tomb_src.rfind(r"\t79").unwrap();
        let _ = assert_edit_matches_cold(
            &tomb_init,
            &mut tomb_src,
            tail_t..(tail_t + 4),
            r"\t42",
            &base_env,
            &mut cache,
        );

        // Large-N top-level definitions (`N = 2,500` distinct `\gdef\d_k{k}`, well beyond `max_macros = 512`
        // since definitions are not bounded by expansion budget!):
        let mut many_defs = String::with_capacity(2500 * 18);
        for i in 0..2500 {
            if i > 0 {
                many_defs.push(' ');
            }
            many_defs.push_str(&format!(r"\gdef\d{i}{{x}}"));
        }
        many_defs.push_str(r" \d0 + \d1250 + \d2499");

        let mut batch_env = base_env.clone();
        let batch_many =
            parse_strict_via_full(&many_defs, &MOCK_REGISTRY, &mut batch_env, MathLevel::Disp)
                .expect("2,500 top-level definitions must parse cleanly in O(N)");
        let mut many_cache = ParseCache::new(10505);
        let full_many = parse_full(
            &many_defs,
            &MOCK_REGISTRY,
            &base_env,
            &mut many_cache,
            MathLevel::Disp,
        );
        assert!(full_many.notices.is_empty());
        assert_eq!(batch_many.root, full_many.program.root);
        assert!(batch_env.semantically_eq(&full_many.env_after_recovered));

        let end_pos = many_defs.rfind(r"\d2499").unwrap();
        let _ = assert_edit_matches_cold(
            &full_many,
            &mut many_defs,
            end_pos..(end_pos + 6),
            r"\d1999",
            &base_env,
            &mut many_cache,
        );
    }

    // 4. Differential fuzz with `[{3}]` optional brackets and macro-wrapped `\color{...}` tokens:
    {
        const VOCAB: &[&str] = &[
            "x",
            " + ",
            "{",
            "}",
            r"\sqrt[{3}]{x}",
            r"\sqrt[{a]b}]{y}",
            r"\sqrt[a[b]]{z}",
            r"\def\red{\color{red}}",
            r"\gdef\blue{\color{blue}}",
            r"\red ",
            r"\blue ",
            r"\color{red}",
            r"\def\vb{\verb|{|}",
            r"\vb ",
            r"\frac{1}{2}",
        ];
        let mut rng = 0x5EED_C0DE_2026_0005u64;
        let next_u64 = |s: &mut u64| -> u64 {
            *s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *s
        };
        let mut cache = ParseCache::new(10506);
        for _chain in 0..150 {
            let mut src = String::new();
            let init_toks = 6 + (next_u64(&mut rng) % 14) as usize;
            for _ in 0..init_toks {
                src.push_str(VOCAB[(next_u64(&mut rng) as usize) % VOCAB.len()]);
            }
            let mut cur = parse_full(&src, &MOCK_REGISTRY, &base_env, &mut cache, MathLevel::Disp);
            for _step in 0..15 {
                let len = src.len();
                let a = if len == 0 {
                    0
                } else {
                    (next_u64(&mut rng) as usize) % (len + 1)
                };
                let b = (a + ((next_u64(&mut rng) as usize) % 6)).min(len);
                let ins = VOCAB[(next_u64(&mut rng) as usize) % VOCAB.len()];
                cur = assert_edit_matches_cold(&cur, &mut src, a..b, ins, &base_env, &mut cache);
            }
        }
    }
}

#[test]
fn round6_claude_and_codex_reproducers() {
    let base_env = mock_env();
    let filler = (0..40)
        .map(|i| format!("a_{{{i}}}"))
        .collect::<Vec<_>>()
        .join(" + ");

    // 1. Claude #4876675870: `GetBrackets` stops at the first brace-depth-0 `]` without nesting `[`:
    //    - `\sqrt[[a]]{x}` -> degree is `[a`, radicand is `]`, followed by separate group `{x}`.
    //    - `\sqrt[a[b]{x}` -> degree is `a[b`, radicand is `x` (`OK`).
    {
        let mut cache = ParseCache::new(10601);
        let f_double_br = parse_full(
            r"\sqrt[[a]]{x}",
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(f_double_br.notices.is_empty());
        let SemanticKind::Row {
            items: top_items, ..
        } = &f_double_br.program.root.kind
        else {
            panic!("expected root Row");
        };
        assert_eq!(
            top_items.len(),
            2,
            "expected Radical(\\sqrt[[a]]) followed by separate BraceGroup({{x}}), got {top_items:?}"
        );
        match &top_items[0].node.kind {
            SemanticKind::Radical {
                deg: Some(deg),
                body,
            } => {
                assert!(matches!(
                    body.node.kind,
                    SemanticKind::Sym { raw_ch: ']', .. }
                ));
                if let SemanticKind::Row {
                    items: deg_items, ..
                } = &deg.node.kind
                {
                    assert_eq!(deg_items.len(), 2);
                    assert!(matches!(
                        deg_items[0].node.kind,
                        SemanticKind::Sym { raw_ch: '[', .. }
                    ));
                    assert!(matches!(
                        deg_items[1].node.kind,
                        SemanticKind::Sym { raw_ch: 'a', .. }
                    ));
                } else {
                    panic!("expected degree Row");
                }
            }
            other => panic!("expected Radical, got {other:?}"),
        }

        let mut b_env = base_env.clone();
        let b_open_br = parse_strict_via_full(
            r"\sqrt[a[b]{x}",
            &MOCK_REGISTRY,
            &mut b_env,
            MathLevel::Disp,
        )
        .expect("\\sqrt[a[b]{x} must succeed matching MathJax 4.1.3");
        let f_open_br = parse_full(
            r"\sqrt[a[b]{x}",
            &MOCK_REGISTRY,
            &base_env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(f_open_br.notices.is_empty());
        assert_eq!(b_open_br.root, f_open_br.program.root);
    }

    // 2. Claude #4876675890: `BracedRawArg` balances nested `{...}` in both direct source and macro splices:
    {
        let mut cache = ParseCache::new(10602);
        for ok_raw in [
            r"\color{r{e}d}x",
            r"\color{r{{e}}d}x",
            r"\def\m{\color{r{e}d}}\m x",
            r"\def\p#1{\color{#1}}\p{r{e}d}x",
        ] {
            let mut e = base_env.clone();
            let b = parse_strict_via_full(ok_raw, &MOCK_REGISTRY, &mut e, MathLevel::Disp)
                .unwrap_or_else(|err| panic!("expected `{ok_raw}` to succeed, got {err:?}"));
            let f = parse_full(
                ok_raw,
                &MOCK_REGISTRY,
                &base_env,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                f.notices.is_empty(),
                "unexpected notices on `{ok_raw}`: {:?}",
                f.notices
            );
            assert_eq!(b.root, f.program.root);
        }

        let mut unbal_env = base_env.clone();
        let unbal_err = parse_strict_via_full(
            r"\color{r{ed}x",
            &MOCK_REGISTRY,
            &mut unbal_env,
            MathLevel::Disp,
        )
        .expect_err("unbalanced `{` inside BracedRawArg must fail");
        assert_eq!(unbal_err.0, ErrorId::MISSING_CLOSE_BRACE);
    }

    // 3. Codex #4876682094 & Claude #4876688346: Disabling `autoload_pkgs` invalidates cached chunks
    //    that depended on Tier-4 autoload (`\extbeta`), matching cold `UndefinedControlSequence`:
    {
        let env_with_autoload = mock_env(); // owner_id = 1, active = BASE, autoload = EXT
        let env_no_autoload = BindingEnv::with_packages(
            env_with_autoload.owner_id,
            &[(PKG_BASE, 5)],
            &[],
            crate::parse::element::PkgMask::EMPTY,
        );
        assert_eq!(
            env_with_autoload.active_pkgs(),
            env_no_autoload.active_pkgs()
        );
        assert_ne!(
            env_with_autoload.non_binding_config_hash128(),
            env_no_autoload.non_binding_config_hash128()
        );

        for initial_src in [
            format!(r"\extbeta + {filler} + z_0"),
            format!(r"{filler} + \extbeta + {filler} + z_0"),
        ] {
            let mut cache = ParseCache::new(10603);
            let mut src = initial_src;
            let f0 = parse_full(
                &src,
                &MOCK_REGISTRY,
                &env_with_autoload,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(f0.notices.is_empty());

            // Warm `ParseCache` under `env_with_autoload`:
            let z0 = src.rfind("z_0").unwrap();
            let f1 = assert_edit_matches_cold(
                &f0,
                &mut src,
                z0..(z0 + 3),
                "z_1",
                &env_with_autoload,
                &mut cache,
            );
            assert!(f1.notices.is_empty());

            // Now edit under `env_no_autoload` reusing the SAME warm `cache`:
            let z1 = src.rfind("z_1").unwrap();
            let f2 = assert_edit_matches_cold(
                &f1,
                &mut src,
                z1..(z1 + 3),
                r"\def\z{q} + b",
                &env_no_autoload,
                &mut cache,
            );
            assert_eq!(
                f2.first_strict_error().map(|(n, _)| n.code),
                Some(ErrorId::UNDEFINED_CONTROL_SEQ.0),
                "warm incremental parse with autoload disabled must report UndefinedControlSequence"
            );
        }
    }

    // 4. Codex #4876682115 & Claude #4876707506: Uniform 1-level-per-group `MAX_NESTING = 800`
    //    across optional `[...]`, mandatory `{...}`, pure `{{{...}}}`, and `\left(...\right)`:
    {
        let handle = std::thread::Builder::new()
            .name("round6-uniform-800-nesting".to_owned())
            .stack_size(2 << 20)
            .spawn(|| {
                let build_nested = |depth: usize, kind: u8| -> String {
                    let mut s = "x".to_owned();
                    for _ in 0..depth {
                        s = match kind {
                            0 => format!(r"\sqrt[{s}]{{1}}"),
                            1 => format!(r"\sqrt{{{s}}}"),
                            2 => format!("{{{s}}}"),
                            _ => format!(r"\left({s}\right)"),
                        };
                    }
                    s
                };

                let env = mock_env();
                for kind in 0..4u8 {
                    let ok_800 = build_nested(800, kind);
                    let mut e_ok = env.clone();
                    assert!(
                        parse_strict_via_full(&ok_800, &MOCK_REGISTRY, &mut e_ok, MathLevel::Disp)
                            .is_ok(),
                        "depth=800 must succeed for kind={kind}"
                    );
                    let mut c_ok = ParseCache::new(10604);
                    let f_ok =
                        parse_full(&ok_800, &MOCK_REGISTRY, &env, &mut c_ok, MathLevel::Disp);
                    assert!(
                        f_ok.notices.is_empty(),
                        "depth=800 full notices must be empty for kind={kind}"
                    );

                    let err_801 = build_nested(801, kind);
                    let mut e_err = env.clone();
                    let b_err = parse_strict_via_full(
                        &err_801,
                        &MOCK_REGISTRY,
                        &mut e_err,
                        MathLevel::Disp,
                    )
                    .expect_err("depth=801 must trigger FormulaNestedTooDeep");
                    assert_eq!(b_err.0, ErrorId::NESTING_TOO_DEEP, "kind={kind}");
                    let f_err =
                        parse_full(&err_801, &MOCK_REGISTRY, &env, &mut c_ok, MathLevel::Disp);
                    assert_eq!(f_err.syntax_root.byte_len, err_801.len() as u32);
                    assert_eq!(
                        f_err.first_strict_error().map(|(n, _)| n.code),
                        Some(ErrorId::NESTING_TOO_DEEP.0),
                        "kind={kind}"
                    );
                }
            })
            .expect("spawn 2 MiB thread");
        handle.join().expect("uniform 800 nesting passed");
    }

    // 5. Codex #4876682124 & Claude #4876707233: Reject unterminated optional macro arguments
    //    (`\opt[a`, `\opt[a}`) and propagate `RECOVERED_AT_END` across incremental slice walls:
    {
        let mut env_opt = mock_env();
        let sym_opt = env_opt.intern_symbol("opt");
        let default_d: Arc<[VirtualAtom]> = Arc::from([VirtualAtom::plain(
            LexAtomKind::CharTok,
            "d",
            RelSpan::new(0, 0),
        )]);
        let body_p0: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
        let shape_opt = MacroShapeSummary {
            has_opt_arg: true,
            ..MacroShapeSummary::default()
        };
        let witness = UserControlSeqDef::compute_witness(
            "opt",
            false,
            None,
            1,
            Some(&default_d),
            None,
            &body_p0,
        );
        let mut dummy_delta = crate::parse::ChunkEnvDelta::default();
        env_opt.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_opt,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_opt,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 1,
                opt_default: Some(default_d),
                leading_prefix: None,
                param_delimiters: None,
                body: body_p0,
                shape: shape_opt,
                witness_hash128: witness,
            })),
            true,
            &mut dummy_delta,
        );

        // Well-formed `\opt` -> `d`, `\opt[a]` -> `a`, `\opt[{a]b}]` -> `a]b`:
        let mut cache = ParseCache::new(10605);
        for ok_opt in [r"\opt", r"\opt[a]", r"\opt[{a]b}]"] {
            let mut eb = env_opt.clone();
            let b = parse_strict_via_full(ok_opt, &MOCK_REGISTRY, &mut eb, MathLevel::Disp)
                .unwrap_or_else(|e| panic!("expected `{ok_opt}` to succeed, got {e:?}"));
            let f = parse_full(
                ok_opt,
                &MOCK_REGISTRY,
                &env_opt,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(f.notices.is_empty());
            assert_eq!(b.root, f.program.root);
        }

        // Unterminated `\opt[a` and `\opt[a b c` -> `MissingCloseBracket` + `RECOVERED_AT_END`:
        for bad_eof in [r"\opt[a", r"\opt[a b c"] {
            let mut eb = env_opt.clone();
            let b_err = parse_strict_via_full(bad_eof, &MOCK_REGISTRY, &mut eb, MathLevel::Disp)
                .expect_err("unterminated optional macro argument must fail");
            assert_eq!(b_err.0, ErrorId::MISSING_CLOSE_BRACKET);
            let f_err = parse_full(
                bad_eof,
                &MOCK_REGISTRY,
                &env_opt,
                &mut cache,
                MathLevel::Disp,
            );
            assert!(
                f_err
                    .syntax_root
                    .flags
                    .contains(NodeFlags::RECOVERED_AT_END),
                "expected RECOVERED_AT_END on `{bad_eof}`"
            );
            let (first_n, strict_off) = f_err.first_strict_error().expect("expected strict error");
            assert_eq!(first_n.code, ErrorId::MISSING_CLOSE_BRACKET.0);
            assert_eq!(strict_off, b_err.2);
        }

        // Stray `}` inside `\opt[a}` -> `ExtraCloseLooking`:
        for bad_brace in [r"\opt[a}", r"{\opt[a}"] {
            let mut eb = env_opt.clone();
            let b_err = parse_strict_via_full(bad_brace, &MOCK_REGISTRY, &mut eb, MathLevel::Disp)
                .expect_err("stray `}` in optional macro argument must fail");
            assert_eq!(b_err.0, ErrorId::EXTRA_CLOSE_LOOKING);
            let f_err = parse_full(
                bad_brace,
                &MOCK_REGISTRY,
                &env_opt,
                &mut cache,
                MathLevel::Disp,
            );
            let (first_n, strict_off) = f_err.first_strict_error().expect("expected strict error");
            assert_eq!(first_n.code, ErrorId::EXTRA_CLOSE_LOOKING.0);
            assert_eq!(strict_off, b_err.2);
        }

        // Multi-chunk incremental edit spanning `\opt[ ... ]` across chunk boundaries:
        let mut slice_src = format!(r"\gdef\k{{1}} + \opt[a + {filler}] + z");
        let mut cur = parse_full(
            &slice_src,
            &MOCK_REGISTRY,
            &env_opt,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(cur.notices.is_empty());
        // Delete `]` so `\opt[a + ...` becomes unterminated, then re-insert `]`:
        let close_br = slice_src.rfind(']').unwrap();
        cur = assert_edit_matches_cold(
            &cur,
            &mut slice_src,
            close_br..(close_br + 1),
            "",
            &env_opt,
            &mut cache,
        );
        assert_eq!(
            cur.first_strict_error().map(|(n, _)| n.code),
            Some(ErrorId::MISSING_CLOSE_BRACKET.0)
        );
        let z_tail = slice_src.rfind(" + z").unwrap();
        cur = assert_edit_matches_cold(
            &cur,
            &mut slice_src,
            z_tail..z_tail,
            "]",
            &env_opt,
            &mut cache,
        );
        assert!(cur.notices.is_empty());
    }
}

#[test]
fn codex_round7_opt_default_span_rebase_and_frozen_alias_symbol_refs() {
    // 1. Codex #4877025721 & Claude #4877059346: Synthesized optional default tokens must rebase
    //    their `origin_span` to the macro invocation span while preserving explicit argument spans,
    //    and `splice_root_window` edits on later `\opt` calls must match cold parses bit-for-bit:
    {
        let mut env_opt = mock_env();
        let mut dummy_delta = crate::parse::ChunkEnvDelta::default();
        let sym_opt = env_opt.intern_symbol("opt");
        let default_d: Arc<[VirtualAtom]> = Arc::from([VirtualAtom::plain(
            LexAtomKind::CharTok,
            "d",
            RelSpan::new(0, 1),
        )]);
        let body_p0: Arc<[MacroBodyPiece]> = Arc::from([MacroBodyPiece::Param(0)]);
        let w_opt = UserControlSeqDef::compute_witness(
            "opt",
            false,
            None,
            1,
            Some(&default_d),
            None,
            &body_p0,
        );
        env_opt.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_opt,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_opt,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 1,
                opt_default: Some(default_d.clone()),
                leading_prefix: None,
                param_delimiters: None,
                body: body_p0,
                shape: MacroShapeSummary {
                    arity: 1,
                    has_opt_arg: true,
                    ..MacroShapeSummary::default()
                },
                witness_hash128: w_opt,
            })),
            true,
            &mut dummy_delta,
        );

        let sym_pair = env_opt.intern_symbol("optpair");
        let body_pair: Arc<[MacroBodyPiece]> = Arc::from([
            MacroBodyPiece::Param(0),
            MacroBodyPiece::Atom(VirtualAtom::plain(
                LexAtomKind::CharTok,
                "+",
                RelSpan::new(0, 1),
            )),
            MacroBodyPiece::Param(1),
        ]);
        let w_pair = UserControlSeqDef::compute_witness(
            "optpair",
            false,
            None,
            2,
            Some(&default_d),
            None,
            &body_pair,
        );
        env_opt.set_binding(
            NamespaceId::CONTROL_SEQ,
            sym_pair,
            BindingValue::ControlSeq(Arc::new(UserControlSeqDef {
                name_sym: sym_pair,
                def_id: None,
                is_undefined_tombstone: false,
                is_unexpandable_token: false,
                frozen_element: None,
                arity: 2,
                opt_default: Some(default_d),
                leading_prefix: None,
                param_delimiters: None,
                body: body_pair,
                shape: MacroShapeSummary {
                    arity: 2,
                    has_opt_arg: true,
                    ..MacroShapeSummary::default()
                },
                witness_hash128: w_pair,
            })),
            true,
            &mut dummy_delta,
        );

        let mut cache = ParseCache::new(10701);

        // `x+\opt`: omitted default `d` is placed at `(2, 4)` (`\opt`), NEVER at offset 0!
        let f_omitted = parse_full(
            r"x+\opt",
            &MOCK_REGISTRY,
            &env_opt,
            &mut cache,
            MathLevel::Disp,
        );
        let SemanticKind::Row { items, .. } = &f_omitted.program.root.kind else {
            panic!("expected root Row");
        };
        let spans_omitted: Vec<(u32, u32)> = items
            .iter()
            .map(|it| (it.rel_src_start, it.src_len))
            .collect();
        assert_eq!(spans_omitted, vec![(0, 1), (1, 1), (2, 4)]);

        // `x+\opt[y]`: explicit argument `y` preserves its actual source span `(7, 1)`!
        let f_explicit = parse_full(
            r"x+\opt[y]",
            &MOCK_REGISTRY,
            &env_opt,
            &mut cache,
            MathLevel::Disp,
        );
        let SemanticKind::Row { items, .. } = &f_explicit.program.root.kind else {
            panic!("expected root Row");
        };
        let spans_explicit: Vec<(u32, u32)> = items
            .iter()
            .map(|it| (it.rel_src_start, it.src_len))
            .collect();
        assert_eq!(spans_explicit, vec![(0, 1), (1, 1), (7, 1)]);

        // `x+\optpair{z}`: synthesized `#1` (`d`) & literal `+` rebase to `\optpair{z}` `(2, 11)`,
        // while mandatory `#2` (`z`) preserves its exact source span `(11, 1)`!
        let f_pair = parse_full(
            r"x+\optpair{z}",
            &MOCK_REGISTRY,
            &env_opt,
            &mut cache,
            MathLevel::Disp,
        );
        let SemanticKind::Row { items, .. } = &f_pair.program.root.kind else {
            panic!("expected root Row");
        };
        let spans_pair: Vec<(u32, u32)> = items
            .iter()
            .map(|it| (it.rel_src_start, it.src_len))
            .collect();
        assert_eq!(spans_pair, vec![(0, 1), (1, 1), (2, 11), (2, 11), (11, 1)]);

        // Claude #4877059346 multi-chunk incremental `splice_root_window` reproducers:
        let filler: String = (0..60)
            .map(|i| format!("a_{{{i}}}"))
            .collect::<Vec<_>>()
            .join(" + ");
        let base_src = format!(r"x + {filler} + \opt + y");
        let base_parsed = parse_full(
            &base_src,
            &MOCK_REGISTRY,
            &env_opt,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(base_parsed.notices.is_empty());

        // Case A: Replace `\opt` with `\opt[q]`:
        {
            let mut s = base_src.clone();
            let pos = s.rfind(r"\opt").unwrap();
            let inc = assert_edit_matches_cold(
                &base_parsed,
                &mut s,
                pos..(pos + 4),
                r"\opt[q]",
                &env_opt,
                &mut cache,
            );
            assert!(inc.stats.ir_reused >= 30);
        }
        // Case B: Insert `' '` immediately after `\opt`:
        {
            let mut s = base_src.clone();
            let after = s.rfind(r"\opt").unwrap() + 4;
            let inc = assert_edit_matches_cold(
                &base_parsed,
                &mut s,
                after..after,
                " ",
                &env_opt,
                &mut cache,
            );
            assert!(inc.stats.ir_reused >= 30);
        }
        // Case C: Insert `z+` immediately before `\opt`:
        {
            let mut s = base_src.clone();
            let before = s.rfind(r"\opt").unwrap();
            let inc = assert_edit_matches_cold(
                &base_parsed,
                &mut s,
                before..before,
                "z+",
                &env_opt,
                &mut cache,
            );
            assert!(inc.stats.ir_reused >= 30);
        }
        // Case D: Insert `[w]` immediately after `\opt`, then delete `[w]` back to `\opt`:
        {
            let mut s = base_src.clone();
            let after = s.rfind(r"\opt").unwrap() + 4;
            let step1 = assert_edit_matches_cold(
                &base_parsed,
                &mut s,
                after..after,
                "[w]",
                &env_opt,
                &mut cache,
            );
            assert!(step1.stats.ir_reused >= 30);
            let step2 = assert_edit_matches_cold(
                &step1,
                &mut s,
                after..(after + 3),
                "",
                &env_opt,
                &mut cache,
            );
            assert!(step2.stats.ir_reused >= 30);
        }
    }

    // 2. Codex #4877025743 & Claude #4877059692: Record symbol references before dispatching
    //    frozen builtin aliases (`\let\a=\alpha`, `\let\myl=\limits`, stop-condition & barrier aliases):
    {
        use crate::parse::symbol::DefId;
        let env = mock_env();
        let mut cache = ParseCache::new(10702);

        // `\let\a=\alpha\a\a`:
        let src_let = r"\let\a=\alpha\a\a";
        let f_let = parse_full(src_let, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        assert!(f_let.notices.is_empty());
        assert_eq!(f_let.symbols.defs.len(), 1);
        let def_a = &f_let.symbols.defs[0];
        assert_eq!(def_a.id, DefId(0));
        assert_eq!(
            f_let
                .symbols
                .definition_at(13)
                .map(|d| (d.id, d.name_span.start, d.name_span.len)),
            Some((DefId(0), 4, 2))
        );
        assert_eq!(
            f_let
                .symbols
                .definition_at(15)
                .map(|d| (d.id, d.name_span.start, d.name_span.len)),
            Some((DefId(0), 4, 2))
        );
        let ref_spans: Vec<(u32, u32)> = f_let
            .symbols
            .references_to(DefId(0))
            .map(|r| (r.span.start, r.span.len))
            .collect();
        assert_eq!(ref_spans, vec![(13, 2), (15, 2)]);

        // Frozen trailing `NucleusModifier` alias `\let\myl=\limits \sum\myl_0^n + \sum\myl_1^m`:
        let src_lim = r"\let\myl=\limits \sum\myl_0^n + \sum\myl_1^m";
        let f_lim = parse_full(src_lim, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        assert!(f_lim.notices.is_empty());
        assert_eq!(f_lim.symbols.defs.len(), 1);
        let first_myl = src_lim.find(r"\myl_0").unwrap() as u32;
        let second_myl = src_lim.find(r"\myl_1").unwrap() as u32;
        assert_eq!(
            f_lim.symbols.definition_at(first_myl).map(|d| d.id),
            Some(DefId(0))
        );
        assert_eq!(
            f_lim.symbols.definition_at(second_myl).map(|d| d.id),
            Some(DefId(0))
        );
        let lim_ref_spans: Vec<(u32, u32)> = f_lim
            .symbols
            .references_to(DefId(0))
            .map(|r| (r.span.start, r.span.len))
            .collect();
        assert_eq!(lim_ref_spans, vec![(first_myl, 4), (second_myl, 4)]);

        // Frozen delimiter / barrier / split aliases (`\right`, `\middle`, `\\`, `\end`, `\over`):
        let src_barriers = r"\let\myr=\right \let\mym=\middle \let\myrow=\\ \let\myend=\end \let\myov=\over \left( a \mym| b \myr) + \begin{matrix} c \myrow d \myend{matrix} + {u \myov v}";
        let f_bar = parse_full(
            src_barriers,
            &MOCK_REGISTRY,
            &env,
            &mut cache,
            MathLevel::Disp,
        );
        assert!(f_bar.notices.is_empty());
        assert_eq!(f_bar.symbols.defs.len(), 5);
        for idx in 0..5u32 {
            let refs_for_def: Vec<_> = f_bar.symbols.references_to(DefId(idx)).collect();
            assert_eq!(
                refs_for_def.len(),
                1,
                "expected 1 recorded reference for frozen alias DefId({idx})"
            );
        }

        // Multi-chunk incremental edits & cache invalidation when shadowing builtin `\limits` or editing `\let\a=\alpha`:
        let filler: String = (0..50)
            .map(|i| format!("u_{{{i}}}"))
            .collect::<Vec<_>>()
            .join(" + ");
        let mut inc_src = format!(r"\let\a=\alpha + {filler} + \a + \sum\limits_0^n + z");
        let mut cur = parse_full(&inc_src, &MOCK_REGISTRY, &env, &mut cache, MathLevel::Disp);
        assert_eq!(cur.symbols.references_to(DefId(0)).count(), 1);

        // Append another ` + \a` at the tail (root-window splice preserves `DefId(0)` and adds new ref):
        let z_pos = inc_src.rfind("z").unwrap();
        cur = assert_edit_matches_cold(
            &cur,
            &mut inc_src,
            z_pos..(z_pos + 1),
            r"z + \a",
            &env,
            &mut cache,
        );
        assert_eq!(cur.symbols.references_to(DefId(0)).count(), 2);

        // Prepend `\gdef\limits{X} + ` at offset 0 so the cached tail chunk containing `\sum\limits_0^n`
        // must invalidate via its negative `active_read_set` probe on `"limits"`!
        let cur = assert_edit_matches_cold(
            &cur,
            &mut inc_src,
            0..0,
            r"\gdef\limits{X} + ",
            &env,
            &mut cache,
        );
        assert!(cur.notices.is_empty());
    }
}
