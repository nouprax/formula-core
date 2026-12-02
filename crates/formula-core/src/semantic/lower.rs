//! Stream-accurate TeX macro expansion and CST-to-Semantic IR lowering (**INV-3**).

use std::sync::Arc;

use crate::cst::{CstElement, CstNode, CstToken, Hasher128, NodeKind, TokenKind};
use crate::ir::{
    EmUnit, ONE_EM, ONE_PT, PaintToken, SLANT_CROSS, SLANT_DOWN, SLANT_UP, ThemeSlot, em_from_f32,
    em_ratio,
};
use crate::symbols::{
    Kind as SymKind, accent_command, classify_char, large_operator, negated, operator_name,
    space_command, styled as style_char, symbol_command,
};
use crate::tape::ParseIssue;
use crate::variants::Variant;

use super::{
    CachedScopeIr, ColPlacement, DefPatPart, FontChoice, MacroDef, MacroDelta, MacroEnv,
    MacroReadSet, MathLevel, ProbeSpace, ScopeCost, ScopeMode, SemAtomClass, SemDim, SemLimits,
    SemanticCache, SemanticItem, SemanticKind, SemanticNode, SemanticStepCounts, UserEnvDef,
    count_semantic_nodes,
};

const MAX_EXPANSIONS: usize = 2_048;
const MAX_SUBST_TOKENS: usize = 16_384;
const MAX_SUBST_BYTES: usize = 65_536;
const MAX_EXPANDED_TOKENS: usize = 32_768;
const MAX_EXPANDED_BYTES: usize = 262_144;
const MAX_LOWER_WORK: usize = 65_536;
const MAX_NESTING: usize = 32;

/// Cumulative expansion & work budget shared across an entire `lower_cst` pass so
/// recursive or branching macros/user-environments cannot amplify exponentially.
#[derive(Default)]
pub(super) struct LowerBudget {
    pub(super) expansions: usize,
    pub(super) expanded_tokens: usize,
    pub(super) expanded_bytes: usize,
    pub(super) work_steps: usize,
}

impl LowerBudget {
    #[inline]
    pub(super) fn can_reuse(&self, cost: &ScopeCost) -> bool {
        self.expansions.saturating_add(cost.expansions) <= MAX_EXPANSIONS
            && self.expanded_tokens.saturating_add(cost.expanded_tokens) <= MAX_EXPANDED_TOKENS
            && self.expanded_bytes.saturating_add(cost.expanded_bytes) <= MAX_EXPANDED_BYTES
            && self.work_steps.saturating_add(cost.child_work_steps) <= MAX_LOWER_WORK
    }

    #[inline]
    pub(super) fn apply(&mut self, cost: &ScopeCost) {
        self.expansions = self.expansions.saturating_add(cost.expansions);
        self.expanded_tokens = self.expanded_tokens.saturating_add(cost.expanded_tokens);
        self.expanded_bytes = self.expanded_bytes.saturating_add(cost.expanded_bytes);
        self.work_steps = self.work_steps.saturating_add(cost.child_work_steps);
    }

    #[inline]
    pub(super) fn can_reuse_with_entry(&self, cost: &ScopeCost) -> bool {
        self.work_steps < MAX_LOWER_WORK
            && self
                .work_steps
                .saturating_add(1)
                .saturating_add(cost.child_work_steps)
                <= MAX_LOWER_WORK
            && self.expansions.saturating_add(cost.expansions) <= MAX_EXPANSIONS
            && self.expanded_tokens.saturating_add(cost.expanded_tokens) <= MAX_EXPANDED_TOKENS
            && self.expanded_bytes.saturating_add(cost.expanded_bytes) <= MAX_EXPANDED_BYTES
    }

    #[inline]
    pub(super) fn apply_with_entry(&mut self, cost: &ScopeCost) {
        self.work_steps = self.work_steps.saturating_add(1);
        self.apply(cost);
    }
}

/// Entry point lowering a CST root into a position-independent [`SemanticNode`] tree.
pub fn lower_cst(
    root: &Arc<CstNode>,
    cache: &mut SemanticCache,
) -> (Arc<SemanticNode>, Vec<ParseIssue>, SemanticStepCounts) {
    let mut env = MacroEnv::new();
    let mut counts = SemanticStepCounts::default();
    let mut budget = LowerBudget::default();
    let mode = ScopeMode::default();
    let out = lower_scope_cached(
        root,
        0,
        mode,
        &mut env,
        cache,
        &mut counts,
        &mut budget,
        0,
        true,
    );
    let issues = out.issues.iter().cloned().collect();
    (out.node, issues, counts)
}

#[derive(Clone)]
pub(super) struct ScopeOut {
    pub(super) node: Arc<SemanticNode>,
    pub(super) read_set: MacroReadSet,
    pub(super) global_delta: MacroDelta,
    pub(super) issues: Arc<[ParseIssue]>,
    pub(super) max_rel_depth: usize,
    pub(super) cost: ScopeCost,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_scope_cached(
    cst_node: &Arc<CstNode>,
    abs_offset: u32,
    mode: ScopeMode,
    caller_env: &mut MacroEnv,
    cache: &mut SemanticCache,
    counts: &mut SemanticStepCounts,
    budget: &mut LowerBudget,
    depth: usize,
    is_root: bool,
) -> ScopeOut {
    if depth > MAX_NESTING {
        counts.ir_rebuilt = counts.ir_rebuilt.saturating_add(1);
        return ScopeOut {
            node: Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Malformed {
                    label: "max nesting exceeded".into(),
                },
            )),
            read_set: MacroReadSet::default(),
            global_delta: MacroDelta::default(),
            issues: Arc::from([ParseIssue {
                code: "max-depth",
                reason: "maximum TeX nesting depth exceeded".into(),
                utf8_offset: abs_offset,
                src_len: cst_node.text_len,
            }]),
            max_rel_depth: 0,
            cost: ScopeCost::default(),
        };
    }

    if budget.work_steps >= MAX_LOWER_WORK {
        counts.ir_rebuilt = counts.ir_rebuilt.saturating_add(1);
        return ScopeOut {
            node: Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Malformed {
                    label: "expansion budget exceeded".into(),
                },
            )),
            read_set: MacroReadSet::default(),
            global_delta: MacroDelta::default(),
            issues: Arc::from([ParseIssue {
                code: "macro-loop",
                reason: "cumulative expansion work budget exceeded".into(),
                utf8_offset: abs_offset,
                src_len: cst_node.text_len,
            }]),
            max_rel_depth: 0,
            cost: ScopeCost::default(),
        };
    }
    budget.work_steps = budget.work_steps.saturating_add(1);

    let can_memoize = !is_root
        && matches!(
            cst_node.kind,
            NodeKind::BraceScope | NodeKind::CmdScope | NodeKind::EnvCell | NodeKind::EnvScope
        );

    if can_memoize
        && let Some(hit) = cache.probe(cst_node.hash128, mode, caller_env, depth, MAX_NESTING)
        && budget.can_reuse(&hit.cost)
    {
        budget.apply(&hit.cost);
        let hit_node = Arc::clone(&hit.node);
        let hit_reads = hit.read_set.clone();
        let hit_global = hit.global_delta.clone();
        let hit_rel_depth = hit.max_rel_depth;
        let hit_cost = hit.cost;
        let hit_issues: Vec<ParseIssue> = hit
            .issues
            .iter()
            .map(|iss| ParseIssue {
                code: iss.code,
                reason: iss.reason.clone(),
                utf8_offset: abs_offset.saturating_add(iss.utf8_offset),
                src_len: iss.src_len,
            })
            .collect();
        if hit_global.has_entries() {
            caller_env.merge_from(&hit_global);
        }
        counts.ir_reused = counts
            .ir_reused
            .saturating_add(count_semantic_nodes(&hit_node));
        return ScopeOut {
            node: hit_node,
            read_set: hit_reads,
            global_delta: hit_global,
            issues: hit_issues.into(),
            max_rel_depth: hit_rel_depth,
            cost: hit_cost,
        };
    }

    let start_expansions = budget.expansions;
    let start_expanded_tokens = budget.expanded_tokens;
    let start_expanded_bytes = budget.expanded_bytes;
    let start_work_steps = budget.work_steps;
    let mut scoped_env = caller_env.clone();
    let mut ctx = LowerCtx {
        env: &mut scoped_env,
        local_delta: MacroDelta::default(),
        global_delta: MacroDelta::default(),
        read_set: MacroReadSet::default(),
        rel_issues: Vec::new(),
        cache,
        counts,
        budget,
        depth,
        max_abs_depth: depth,
        scope_abs_base: abs_offset,
    };

    let node = match cst_node.kind {
        NodeKind::Root | NodeKind::EnvCell => {
            let items = lower_element_slice(&cst_node.children, 0, mode, &mut ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            ))
        }
        NodeKind::BraceScope => {
            let inner = if cst_node.children.len() >= 2 {
                &cst_node.children[1..cst_node.children.len() - 1]
            } else {
                &[][..]
            };
            let items = lower_element_slice(inner, 1, mode, &mut ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        NodeKind::CmdScope => {
            let inner = if cst_node.children.len() >= 2 {
                &cst_node.children[1..cst_node.children.len() - 1]
            } else {
                &[][..]
            };
            let items = lower_element_slice(inner, 11, mode, &mut ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: true,
                    edit_zone: true,
                },
            ))
        }
        NodeKind::EnvScope => lower_env_scope_node(cst_node, mode, &mut ctx),
        NodeKind::EnvRow => {
            let items = lower_element_slice(&cst_node.children, 0, mode, &mut ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            Arc::new(SemanticNode::new(
                cst_node.text_len,
                SemanticKind::Row {
                    items: items.into(),
                    is_brace_scope: false,
                    edit_zone: true,
                },
            ))
        }
        NodeKind::MalformedScope => {
            ctx.rel_issues.push(ParseIssue {
                code: "unbalanced-scope",
                reason: "unclosed or crossed delimiter scope".into(),
                utf8_offset: 0,
                src_len: cst_node.text_len,
            });
            // Recover gracefully: lower inner tokens best-effort so live typing stays responsive!
            let inner_items = lower_malformed_best_effort(cst_node, mode, &mut ctx);
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            if inner_items.is_empty() {
                Arc::new(SemanticNode::new(
                    cst_node.text_len,
                    SemanticKind::Malformed {
                        label: cst_node.reconstruct_text(),
                    },
                ))
            } else {
                let inner_row = Arc::new(SemanticNode::new(
                    cst_node.text_len,
                    SemanticKind::Row {
                        items: inner_items.into(),
                        is_brace_scope: true,
                        edit_zone: true,
                    },
                ));
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                Arc::new(SemanticNode::new(
                    cst_node.text_len,
                    SemanticKind::Boxed {
                        body: SemanticItem {
                            rel_src_start: 0,
                            src_len: cst_node.text_len,
                            node: inner_row,
                        },
                        ink: PaintToken::Inherit,
                        surface: PaintToken::Semantic(ThemeSlot::ErrorSurface),
                        border_ink: PaintToken::Semantic(ThemeSlot::ErrorStroke),
                        border_thickness: SemDim::fixed_em(ONE_PT / 2),
                        border_dashed: true,
                        border_sides: 0x0F,
                        padding: SemDim::fixed_em(ONE_PT),
                        width_override: None,
                        placement: ColPlacement::Mid,
                        class: SemAtomClass::Ord,
                    },
                ))
            }
        }
    };

    let rel_issues: Arc<[ParseIssue]> = ctx.rel_issues.into();
    let global_delta = ctx.global_delta;
    let read_set = ctx.read_set;
    let max_rel_depth = ctx.max_abs_depth.saturating_sub(depth);
    let cost = ScopeCost {
        expansions: ctx.budget.expansions.saturating_sub(start_expansions),
        expanded_tokens: ctx
            .budget
            .expanded_tokens
            .saturating_sub(start_expanded_tokens),
        expanded_bytes: ctx
            .budget
            .expanded_bytes
            .saturating_sub(start_expanded_bytes),
        child_work_steps: ctx.budget.work_steps.saturating_sub(start_work_steps),
    };
    let hit_resource_limit = rel_issues
        .iter()
        .any(|iss| matches!(iss.code, "max-depth" | "macro-loop" | "macro-buffer"));

    if global_delta.has_entries() {
        caller_env.merge_from(&global_delta);
    }

    if can_memoize && !hit_resource_limit {
        cache.insert(
            cst_node.hash128,
            mode,
            CachedScopeIr {
                node: Arc::clone(&node),
                read_set: read_set.clone(),
                global_delta: global_delta.clone(),
                issues: Arc::clone(&rel_issues),
                max_rel_depth,
                cost,
            },
        );
    }

    let abs_issues: Vec<ParseIssue> = rel_issues
        .iter()
        .map(|iss| ParseIssue {
            code: iss.code,
            reason: iss.reason.clone(),
            utf8_offset: abs_offset.saturating_add(iss.utf8_offset),
            src_len: iss.src_len,
        })
        .collect();

    ScopeOut {
        node,
        read_set,
        global_delta,
        issues: abs_issues.into(),
        max_rel_depth,
        cost,
    }
}

fn lower_malformed_best_effort(
    cst_node: &CstNode,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Vec<SemanticItem> {
    // Skip leading `{` or `\begingroup` or孤立 `}` so live-typing `{a + b` shows `a + b` inside ErrorSurface!
    if cst_node.children.is_empty() {
        return Vec::new();
    }
    let first_skip = cst_node.children.first().is_some_and(|el| {
        el.as_token().is_some_and(|t| {
            matches!(t.kind(), TokenKind::OpenBrace | TokenKind::CloseBrace)
                || (t.kind() == TokenKind::ControlWord
                    && matches!(
                        t.as_str(),
                        "\\begingroup" | "\\endgroup" | "\\begin" | "\\end"
                    ))
        })
    });
    if first_skip && cst_node.children.len() == 1 {
        return Vec::new();
    }
    let start_idx = usize::from(first_skip);
    let base_rel: u32 = cst_node.children[..start_idx]
        .iter()
        .map(CstElement::text_len)
        .sum();
    lower_element_slice(&cst_node.children[start_idx..], base_rel, mode, ctx)
}

struct LowerCtx<'a, 'b> {
    env: &'a mut MacroEnv,
    local_delta: MacroDelta,
    global_delta: MacroDelta,
    read_set: MacroReadSet,
    rel_issues: Vec<ParseIssue>,
    cache: &'b mut SemanticCache,
    counts: &'b mut SemanticStepCounts,
    budget: &'b mut LowerBudget,
    depth: usize,
    max_abs_depth: usize,
    scope_abs_base: u32,
}

impl LowerCtx<'_, '_> {
    fn probe_macro(&mut self, name: &str) -> Option<MacroDef> {
        let found = self.env.lookup_macro(name).cloned();
        if !self.local_delta.macros.contains_key(name) {
            self.read_set.record(
                ProbeSpace::Macro,
                name,
                found.as_ref().map(|d| d.def_hash128),
            );
        }
        found
    }

    fn probe_env(&mut self, name: &str) -> Option<UserEnvDef> {
        let found = self.env.lookup_env(name).cloned();
        if !self.local_delta.envs.contains_key(name) {
            self.read_set
                .record(ProbeSpace::Env, name, found.as_ref().map(|d| d.def_hash128));
        }
        found
    }

    fn probe_color(&mut self, name: &str) -> Option<PaintToken> {
        let found = self.env.lookup_color(name);
        if !self.local_delta.colors.contains_key(name) {
            self.read_set
                .record(ProbeSpace::Color, name, found.map(|(_, h)| h));
        }
        found.map(|(tok, _)| tok)
    }

    fn install_macro(&mut self, name: String, def: MacroDef, is_global: bool) {
        self.env.define_macro(name.clone(), def.clone());
        self.local_delta.macros.insert(name.clone(), def.clone());
        if is_global {
            self.global_delta.macros.insert(name, def);
        }
    }

    fn install_color(&mut self, name: String, paint: PaintToken) {
        self.env.define_color(name.clone(), paint);
        if let Some(entry) = self.env.lookup_color(&name) {
            self.local_delta.colors.insert(name.clone(), entry);
            self.global_delta.colors.insert(name, entry);
        }
    }

    fn issue(&mut self, code: &'static str, reason: impl Into<String>, rel_off: u32, len: u32) {
        if matches!(code, "max-depth" | "macro-loop" | "macro-buffer")
            && self.rel_issues.iter().filter(|i| i.code == code).count() >= 4
        {
            return;
        }
        self.rel_issues.push(ParseIssue {
            code,
            reason: reason.into(),
            utf8_offset: rel_off,
            src_len: len,
        });
    }

    pub(super) fn with_local_group<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved_env = self.env.clone();
        let mut saved_local = self.local_delta.clone();
        let saved_global = std::mem::take(&mut self.global_delta);
        let out = f(self);
        let inner_global = std::mem::replace(&mut self.global_delta, saved_global);
        *self.env = saved_env;
        if inner_global.has_entries() {
            self.env.merge_from(&inner_global);
            self.global_delta.merge_from(&inner_global);
            saved_local.merge_from(&inner_global);
        }
        self.local_delta = saved_local;
        out
    }

    pub(super) fn merge_child_scope(&mut self, child: &ScopeOut) {
        self.max_abs_depth = self.max_abs_depth.max(
            self.depth
                .saturating_add(1)
                .saturating_add(child.max_rel_depth),
        );
        self.read_set
            .extend_outer(&child.read_set, &self.local_delta);
        if child.global_delta.has_entries() {
            self.local_delta.merge_from(&child.global_delta);
            self.global_delta.merge_from(&child.global_delta);
        }
        record_child_issues(self, &child.issues);
    }
}

// ============================================================================
// Stream Cursor Supporting Macro Expansion Pushback (`StreamItem`)
// ============================================================================

#[derive(Clone, Debug)]
enum StreamItem {
    Cst {
        elem: CstElement,
        rel_start: u32,
        src_len: u32,
    },
    Expanded {
        tok: CstToken,
        rel_start: u32,
        src_len: u32,
    },
}

impl StreamItem {
    fn rel_start(&self) -> u32 {
        match self {
            Self::Cst { rel_start, .. } | Self::Expanded { rel_start, .. } => *rel_start,
        }
    }

    fn src_len(&self) -> u32 {
        match self {
            Self::Cst { src_len, .. } | Self::Expanded { src_len, .. } => *src_len,
        }
    }

    pub(super) fn rebased(self, base: u32) -> Self {
        match self {
            Self::Cst {
                elem,
                rel_start,
                src_len,
            } => Self::Cst {
                elem,
                rel_start: rel_start.saturating_sub(base),
                src_len,
            },
            Self::Expanded {
                tok,
                rel_start,
                src_len,
            } => Self::Expanded {
                tok,
                rel_start: rel_start.saturating_sub(base),
                src_len,
            },
        }
    }

    fn as_token(&self) -> Option<&CstToken> {
        match self {
            Self::Cst {
                elem: CstElement::Token(t),
                ..
            } => Some(t),
            Self::Expanded { tok, .. } => Some(tok),
            _ => None,
        }
    }

    fn is_ws_or_comment(&self) -> bool {
        self.as_token()
            .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
    }
}

struct TokenStream {
    /// Stored in **reverse** order so `pop()` / `push()` at the front is $O(1)$!
    rev_queue: Vec<StreamItem>,
}

impl TokenStream {
    pub(super) fn from_items(items: Vec<StreamItem>) -> Self {
        Self {
            rev_queue: items.into_iter().rev().collect(),
        }
    }

    pub(super) fn from_elements(elems: &[CstElement], base_rel: u32) -> Self {
        let mut rev_queue = Vec::with_capacity(elems.len() + 8);
        let mut offsets = Vec::with_capacity(elems.len());
        let mut cur = base_rel;
        for el in elems {
            let len = el.text_len();
            offsets.push((cur, len));
            cur = cur.saturating_add(len);
        }
        for (el, (rel_start, src_len)) in elems.iter().rev().zip(offsets.into_iter().rev()) {
            rev_queue.push(StreamItem::Cst {
                elem: el.clone(),
                rel_start,
                src_len,
            });
        }
        Self { rev_queue }
    }

    fn from_expanded_tokens(toks: &[CstToken], rel_start: u32, src_len: u32) -> Self {
        let mut rev_queue = Vec::with_capacity(toks.len());
        for tok in toks.iter().rev() {
            rev_queue.push(StreamItem::Expanded {
                tok: tok.clone(),
                rel_start,
                src_len,
            });
        }
        Self { rev_queue }
    }

    #[inline]
    fn peek(&self) -> Option<&StreamItem> {
        self.rev_queue.last()
    }

    #[inline]
    fn next(&mut self) -> Option<StreamItem> {
        self.rev_queue.pop()
    }

    #[inline]
    fn push_front(&mut self, item: StreamItem) {
        self.rev_queue.push(item);
    }

    fn push_expanded_tokens(&mut self, toks: &[CstToken], rel_start: u32, src_len: u32) {
        // Synthesize nested `{...}` inside expanded token slices into CstElement::Node(BraceScope)
        // when reading braced arguments, or push raw tokens directly onto `rev_queue`!
        for tok in toks.iter().rev() {
            self.rev_queue.push(StreamItem::Expanded {
                tok: tok.clone(),
                rel_start,
                src_len,
            });
        }
    }

    fn skip_ws_and_comments(&mut self) {
        while self.peek().is_some_and(StreamItem::is_ws_or_comment) {
            self.next();
        }
    }
}

// ============================================================================
// Core Math/Text List Lowering Loop (with Infix `\over` / `\choose` & `\left..\right`)
// ============================================================================

#[derive(Clone, Debug)]
struct PendingInfix {
    rel_start: u32,
    src_len: u32,
    rule_thickness: Option<SemDim>,
    open_delim: Option<char>,
    close_delim: Option<char>,
}

fn lower_element_slice(
    elems: &[CstElement],
    base_rel: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Vec<SemanticItem> {
    let mut stream = TokenStream::from_elements(elems, base_rel);
    lower_stream_until(&mut stream, mode, ctx, StopCond::None).0
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum StopCond {
    None,
    RightDelim,
    OfKeyword,
    OverKeyword,
}

#[derive(Debug)]
enum StopReason {
    Eof,
    RightDelim {
        delim: Option<char>,
        rel_start: u32,
        end_rel: u32,
    },
    MiddleDelim {
        delim: Option<char>,
        rel_start: u32,
        src_len: u32,
    },
    OfKeyword {
        end_rel: u32,
    },
    OverKeyword {
        end_rel: u32,
    },
}

fn lower_stream_until(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason) {
    let (items, reason, _) = lower_stream_until_mode(stream, mode, ctx, stop);
    (items, reason)
}

fn lower_stream_until_mode(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    if ctx.depth > MAX_NESTING {
        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
        ctx.issue("max-depth", "maximum TeX nesting depth exceeded", 0, 0);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        return (
            vec![SemanticItem {
                rel_src_start: 0,
                src_len: 0,
                node: Arc::new(SemanticNode::new(
                    0,
                    SemanticKind::Malformed {
                        label: "max nesting exceeded".into(),
                    },
                )),
            }],
            StopReason::Eof,
            mode,
        );
    }
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    let res = lower_stream_until_inner(stream, mode, ctx, stop);
    ctx.depth -= 1;
    res
}

struct ExpandedGroupFrame {
    outer_stream: TokenStream,
    parent_items: Vec<SemanticItem>,
    parent_infix: Option<(Vec<SemanticItem>, PendingInfix)>,
    parent_mode: ScopeMode,
    saved_env: MacroEnv,
    saved_local: MacroDelta,
    saved_global: MacroDelta,
    group_rel_start: u32,
    group_src_len: u32,
    in_text: bool,
}

fn lower_stream_until_inner(
    stream: &mut TokenStream,
    mut mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    let mut items: Vec<SemanticItem> = Vec::new();
    let mut infix: Option<(Vec<SemanticItem>, PendingInfix)> = None;
    let mut stop_reason = StopReason::Eof;
    let mut group_stack: Vec<ExpandedGroupFrame> = Vec::new();

    loop {
        let Some(item) = stream.next() else {
            let Some(mut frame) = group_stack.pop() else {
                break;
            };
            ctx.depth = ctx.depth.saturating_sub(1);
            if let Some((num_items, inf)) = infix.take() {
                let den_items = std::mem::take(&mut items);
                items.push(build_infix_frac_item(num_items, den_items, inf, ctx));
            }
            let sub_items = std::mem::take(&mut items);
            let inner_global = std::mem::replace(&mut ctx.global_delta, frame.saved_global);
            *stream = frame.outer_stream;
            *ctx.env = frame.saved_env;
            if inner_global.has_entries() {
                ctx.env.merge_from(&inner_global);
                ctx.global_delta.merge_from(&inner_global);
                frame.saved_local.merge_from(&inner_global);
            }
            ctx.local_delta = frame.saved_local;
            mode = frame.parent_mode;
            infix = frame.parent_infix;
            items = frame.parent_items;

            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            let group_node = Arc::new(SemanticNode::new(
                frame.group_src_len,
                SemanticKind::Row {
                    items: sub_items.into(),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            ));
            let base_item = SemanticItem {
                rel_src_start: frame.group_rel_start,
                src_len: frame.group_src_len,
                node: group_node,
            };
            if frame.in_text {
                items.push(base_item);
            } else {
                let scripted = attach_trailing_scripts(base_item, stream, mode, ctx);
                items.push(scripted);
            }
            continue;
        };

        let item_start = item.rel_start();
        let item_len = item.src_len();
        let is_expanded = matches!(item, StreamItem::Expanded { .. });

        match item {
            StreamItem::Cst {
                elem: CstElement::Node(cst_sub),
                rel_start,
                src_len,
            } => {
                if mode.in_text {
                    let sub_out = lower_scope_cached(
                        &cst_sub,
                        ctx.scope_abs_base.saturating_add(rel_start),
                        mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    );
                    ctx.merge_child_scope(&sub_out);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: sub_out.node,
                    });
                    continue;
                }

                let sub_out = lower_scope_cached(
                    &cst_sub,
                    ctx.scope_abs_base.saturating_add(rel_start),
                    mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    false,
                );
                ctx.merge_child_scope(&sub_out);

                // Empty `{}` inside math sequence: emit `Placeholder` inside `Row` so caret can land!
                let base_node =
                    if is_empty_brace_row(&sub_out.node) && cst_sub.kind == NodeKind::BraceScope {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        Arc::new(SemanticNode::new(
                            src_len,
                            SemanticKind::Row {
                                items: Arc::from([SemanticItem {
                                    rel_src_start: (src_len / 2),
                                    src_len: 0,
                                    node: ph,
                                }]),
                                is_brace_scope: true,
                                edit_zone: true,
                            },
                        ))
                    } else {
                        sub_out.node
                    };

                let base_item = SemanticItem {
                    rel_src_start: rel_start,
                    src_len,
                    node: base_node,
                };
                let scripted = attach_trailing_scripts(base_item, stream, mode, ctx);
                items.push(scripted);
            }
            StreamItem::Cst {
                elem: CstElement::Token(tok),
                rel_start,
                src_len,
            }
            | StreamItem::Expanded {
                tok,
                rel_start,
                src_len,
            } => {
                let is_cmd_group_open = tok.kind() == TokenKind::ControlWord && {
                    let (cs, frozen) = split_control_word_name(tok.as_str());
                    cs == "begingroup" && (frozen || ctx.probe_macro("begingroup").is_none())
                };
                if tok.kind() == TokenKind::OpenBrace || is_cmd_group_open {
                    // Expanded `{ ... }` or `\begingroup ... \endgroup` from a macro body!
                    // Lower iteratively on `group_stack` using zero C call-stack frames.
                    let (group_toks, group_end) = if is_cmd_group_open {
                        collect_expanded_cmd_group(stream, rel_start.saturating_add(src_len))
                    } else {
                        (
                            collect_expanded_brace_group(stream),
                            rel_start.saturating_add(src_len),
                        )
                    };
                    let span_len = group_end.saturating_sub(rel_start).max(src_len);
                    if ctx.depth >= MAX_NESTING {
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth + 1);
                        ctx.issue(
                            "max-depth",
                            "maximum TeX nesting depth exceeded",
                            rel_start,
                            span_len,
                        );
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        items.push(SemanticItem {
                            rel_src_start: rel_start,
                            src_len: span_len,
                            node: Arc::new(SemanticNode::new(
                                span_len,
                                SemanticKind::Malformed {
                                    label: "max nesting exceeded".into(),
                                },
                            )),
                        });
                        continue;
                    }
                    let sub_stream = TokenStream::from_expanded_tokens(&group_toks, 0, span_len);
                    let outer_stream = std::mem::replace(stream, sub_stream);
                    ctx.depth += 1;
                    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                    group_stack.push(ExpandedGroupFrame {
                        outer_stream,
                        parent_items: std::mem::take(&mut items),
                        parent_infix: infix.take(),
                        parent_mode: mode,
                        saved_env: ctx.env.clone(),
                        saved_local: ctx.local_delta.clone(),
                        saved_global: std::mem::take(&mut ctx.global_delta),
                        group_rel_start: rel_start,
                        group_src_len: span_len,
                        in_text: mode.in_text,
                    });
                    continue;
                }

                if mode.in_text {
                    lower_text_token(
                        tok,
                        rel_start,
                        src_len,
                        is_expanded,
                        stream,
                        &mut mode,
                        ctx,
                        &mut items,
                    );
                    continue;
                }

                match tok.kind() {
                    TokenKind::Whitespace | TokenKind::Comment | TokenKind::OpenBrace => continue,

                    TokenKind::CloseBrace => {
                        ctx.issue("stray-brace", "unexpected '}'", rel_start, src_len);
                    }
                    TokenKind::SuperMark | TokenKind::SubMark => {
                        // Script with no preceding base (`^2` or `{}_1`): attach to empty placeholder base!
                        stream.push_front(StreamItem::Expanded {
                            tok,
                            rel_start,
                            src_len,
                        });
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let empty_base = SemanticItem {
                            rel_src_start: rel_start,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                        };
                        let scripted = attach_trailing_scripts(empty_base, stream, mode, ctx);
                        items.push(scripted);
                    }
                    TokenKind::PrimeMark => {
                        // Standalone prime without preceding atom: attach to empty base.
                        stream.push_front(StreamItem::Expanded {
                            tok,
                            rel_start,
                            src_len,
                        });
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let empty_base = SemanticItem {
                            rel_src_start: rel_start,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                        };
                        let scripted = attach_trailing_scripts(empty_base, stream, mode, ctx);
                        items.push(scripted);
                    }
                    TokenKind::TildeSpace => {
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        items.push(SemanticItem {
                            rel_src_start: rel_start,
                            src_len,
                            node: Arc::new(SemanticNode::new(
                                src_len,
                                SemanticKind::Kern(SemDim::font_em(ONE_EM / 4)),
                            )),
                        });
                    }
                    TokenKind::CellSep => {
                        ctx.issue(
                            "misplaced-align",
                            "misplaced '&' outside table",
                            rel_start,
                            src_len,
                        );
                    }
                    TokenKind::DollarMark => {
                        // Ignore surrounding `$` / `$$` math wrappers gracefully if user included them!
                        continue;
                    }
                    TokenKind::VerbSpan => {
                        let verb_item =
                            build_verb_text_run(tok.as_str(), rel_start, src_len, is_expanded, ctx);
                        items.push(verb_item);
                    }
                    TokenKind::OpenBracket
                    | TokenKind::CloseBracket
                    | TokenKind::HashMark
                    | TokenKind::CharTok => {
                        let ch = tok.as_str().chars().next().unwrap_or('?');
                        let sym_item = make_math_char_item(ch, rel_start, src_len, mode, ctx);
                        let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx);
                        items.push(scripted);
                    }
                    TokenKind::ControlChar => {
                        let (suffix, is_frozen_builtin) = split_control_word_name(tok.as_str());
                        if !is_frozen_builtin
                            && !suffix.is_empty()
                            && let Some(mac) = ctx.probe_macro(suffix)
                        {
                            if ctx.budget.expansions >= MAX_EXPANSIONS {
                                ctx.issue(
                                    "macro-loop",
                                    format!("macro expansion limit exceeded at \\{suffix}"),
                                    rel_start,
                                    src_len,
                                );
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                items.push(SemanticItem {
                                    rel_src_start: rel_start,
                                    src_len,
                                    node: Arc::new(SemanticNode::new(
                                        src_len,
                                        SemanticKind::Malformed {
                                            label: format!("\\{suffix}"),
                                        },
                                    )),
                                });
                                continue;
                            }
                            ctx.budget.expansions += 1;
                            let Some((expanded_toks, total_end)) =
                                expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                            else {
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                items.push(SemanticItem {
                                    rel_src_start: rel_start,
                                    src_len,
                                    node: Arc::new(SemanticNode::new(
                                        src_len,
                                        SemanticKind::Malformed {
                                            label: format!("\\{suffix}"),
                                        },
                                    )),
                                });
                                continue;
                            };
                            let call_len = total_end.saturating_sub(rel_start);
                            stream.push_expanded_tokens(&expanded_toks, rel_start, call_len);
                            continue;
                        }
                        if let Some(sp) = space_command(suffix) {
                            let dim = conv_ast_length(sp);
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            items.push(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
                            });
                        } else if suffix == "\\" {
                            // Top-level `\\`: harmless break/space outside environments.
                            continue;
                        } else if let Some((ch, cls, kind)) = symbol_command(suffix) {
                            let sym_item = make_symbol_item(
                                ch,
                                conv_atom_class(cls),
                                kind,
                                rel_start,
                                src_len,
                                mode,
                                ctx,
                            );
                            let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx);
                            items.push(scripted);
                        } else if let Some(ch) = suffix.chars().next() {
                            let (mapped_ch, cls) = match ch {
                                '{' => ('{', SemAtomClass::Open),
                                '}' => ('}', SemAtomClass::Close),
                                '%' | '&' | '#' | '$' | '_' => (ch, SemAtomClass::Ord),
                                _ => {
                                    let (mc, ac, _) = classify_char(ch);
                                    (mc, conv_atom_class(ac))
                                }
                            };
                            let sym_item = make_symbol_item(
                                mapped_ch,
                                cls,
                                SymKind::Fixed,
                                rel_start,
                                src_len,
                                mode,
                                ctx,
                            );
                            let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx);
                            items.push(scripted);
                        }
                    }
                    TokenKind::ControlWord => {
                        let (name, is_frozen_builtin) = split_control_word_name(tok.as_str());
                        if name.is_empty() {
                            ctx.issue(
                                "dangling-escape",
                                "incomplete control sequence '\\'",
                                rel_start,
                                src_len,
                            );
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            items.push(SemanticItem {
                                rel_src_start: rel_start,
                                src_len,
                                node: Arc::new(SemanticNode::new(
                                    src_len,
                                    SemanticKind::Malformed { label: "\\".into() },
                                )),
                            });
                            continue;
                        }

                        // Stop-condition checks BEFORE macro fallback for `\right`, `\middle`, `\of`
                        // (active only at the outer stream level, not inside an expanded `{...}` group).
                        let active_stop = if group_stack.is_empty() {
                            stop
                        } else {
                            StopCond::None
                        };
                        if active_stop == StopCond::OfKeyword && name == "of" {
                            if !is_frozen_builtin {
                                let _ = ctx.probe_macro(name);
                            }
                            stop_reason = StopReason::OfKeyword {
                                end_rel: item_start.saturating_add(item_len),
                            };
                            break;
                        }
                        if active_stop == StopCond::OverKeyword && name == "over" {
                            if !is_frozen_builtin {
                                let _ = ctx.probe_macro(name);
                            }
                            stop_reason = StopReason::OverKeyword {
                                end_rel: item_start.saturating_add(item_len),
                            };
                            break;
                        }
                        if active_stop == StopCond::RightDelim && name == "right" {
                            if !is_frozen_builtin {
                                let _ = ctx.probe_macro(name);
                            }
                            let (delim, end_rel) = read_delimiter_token(
                                stream,
                                ctx,
                                item_start.saturating_add(item_len),
                            );
                            stop_reason = StopReason::RightDelim {
                                delim,
                                rel_start: item_start,
                                end_rel,
                            };
                            break;
                        }
                        if active_stop == StopCond::RightDelim && name == "middle" {
                            if !is_frozen_builtin {
                                let _ = ctx.probe_macro(name);
                            }
                            let (delim, end_rel) = read_delimiter_token(
                                stream,
                                ctx,
                                item_start.saturating_add(item_len),
                            );
                            stop_reason = StopReason::MiddleDelim {
                                delim,
                                rel_start: item_start,
                                src_len: end_rel.saturating_sub(item_start),
                            };
                            break;
                        }

                        // 1. Probe `MacroEnv` unless frozen by `\let` (records BOTH positive AND negative probes in `MacroReadSet`, INV-3)!
                        if !is_frozen_builtin
                            && !is_macro_def_command(name)
                            && let Some(mac) = ctx.probe_macro(name)
                        {
                            if ctx.budget.expansions >= MAX_EXPANSIONS {
                                ctx.issue(
                                    "macro-loop",
                                    format!("macro expansion limit exceeded at \\{name}"),
                                    rel_start,
                                    src_len,
                                );
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                items.push(SemanticItem {
                                    rel_src_start: rel_start,
                                    src_len,
                                    node: Arc::new(SemanticNode::new(
                                        src_len,
                                        SemanticKind::Malformed {
                                            label: format!("\\{name}"),
                                        },
                                    )),
                                });
                                continue;
                            }
                            ctx.budget.expansions += 1;
                            let Some((expanded_toks, total_end)) =
                                expand_macro_invocation(&mac, stream, rel_start, src_len, ctx)
                            else {
                                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                                items.push(SemanticItem {
                                    rel_src_start: rel_start,
                                    src_len,
                                    node: Arc::new(SemanticNode::new(
                                        src_len,
                                        SemanticKind::Malformed {
                                            label: format!("\\{name}"),
                                        },
                                    )),
                                });
                                continue;
                            };
                            let call_len = total_end.saturating_sub(rel_start);
                            stream.push_expanded_tokens(&expanded_toks, rel_start, call_len);
                            continue;
                        }

                        // 2. Check infix fraction commands (`\over`, `\atop`, `\choose`, `\brace`, `\brack`, `\above`, `*withdelims`).
                        if let Some(pending) =
                            try_parse_infix_fraction(name, rel_start, src_len, stream, ctx)
                        {
                            if infix.is_some() {
                                ctx.issue(
                                    "ambiguous-infix",
                                    format!(
                                        "multiple infix fraction operators (\\{name}) in one group"
                                    ),
                                    rel_start,
                                    src_len,
                                );
                            } else {
                                let num_items = std::mem::take(&mut items);
                                infix = Some((num_items, pending));
                            }
                            continue;
                        }

                        // 2b. Scoped font declarations (`\rm`, `\bf`, `\it`, `\cal`, `\sf`, `\tt`, ...)
                        // apply to the remainder of the current group rather than taking a single argument!
                        if let Some(decl_font) = match_font_declaration(name) {
                            mode.font = decl_font;
                            continue;
                        }

                        // 3. Dispatch built-in TeX / MathJax / `amsmath` control sequence!
                        if let Some(built_item) =
                            dispatch_math_command(name, rel_start, src_len, stream, mode, ctx)
                        {
                            let can_script = !matches!(
                                built_item.node.kind,
                                SemanticKind::StyleChange { .. } | SemanticKind::Kern(_)
                            );
                            let final_item = if can_script {
                                attach_trailing_scripts(built_item, stream, mode, ctx)
                            } else {
                                built_item
                            };
                            items.push(final_item);
                        }
                    }
                }
            }
        }
    }

    if let Some((num_items, inf)) = infix {
        let den_items = items;
        let frac_item = build_infix_frac_item(num_items, den_items, inf, ctx);
        return (vec![frac_item], stop_reason, mode);
    }

    (items, stop_reason, mode)
}

fn record_child_issues(ctx: &mut LowerCtx<'_, '_>, abs_child_issues: &[ParseIssue]) {
    for iss in abs_child_issues {
        ctx.issue(
            iss.code,
            iss.reason.clone(),
            iss.utf8_offset.saturating_sub(ctx.scope_abs_base),
            iss.src_len,
        );
    }
}

fn is_empty_brace_row(node: &SemanticNode) -> bool {
    matches!(
        &node.kind,
        SemanticKind::Row { items, .. } if items.is_empty()
    )
}

fn collect_expanded_brace_group(stream: &mut TokenStream) -> Vec<CstToken> {
    let mut out = Vec::new();
    let mut depth = 1usize;
    while let Some(item) = stream.next() {
        match item {
            StreamItem::Cst { elem, .. } => {
                let text = match elem {
                    CstElement::Token(t) => {
                        match t.kind() {
                            TokenKind::OpenBrace => depth += 1,
                            TokenKind::CloseBrace => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        out.push(t);
                        continue;
                    }
                    CstElement::Node(n) => n.reconstruct_text(),
                };
                out.extend(crate::cst::lex_tokens(&text));
            }
            StreamItem::Expanded { tok, .. } => {
                match tok.kind() {
                    TokenKind::OpenBrace => depth += 1,
                    TokenKind::CloseBrace => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                out.push(tok);
            }
        }
    }
    out
}

fn collect_expanded_cmd_group(stream: &mut TokenStream, initial_end: u32) -> (Vec<CstToken>, u32) {
    let mut out = Vec::new();
    let mut depth = 1usize;
    let mut max_end = initial_end;
    while let Some(item) = stream.next() {
        max_end = max_end.max(item.rel_start().saturating_add(item.src_len()));
        match item {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => {
                    if t.kind() == TokenKind::ControlWord {
                        match t.as_str() {
                            "\\begingroup" => depth += 1,
                            "\\endgroup" => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    out.push(t);
                }
                CstElement::Node(n) => out.extend(crate::cst::lex_tokens(&n.reconstruct_text())),
            },
            StreamItem::Expanded { tok, .. } => {
                if tok.kind() == TokenKind::ControlWord {
                    match tok.as_str() {
                        "\\begingroup" => depth += 1,
                        "\\endgroup" => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                out.push(tok);
            }
        }
    }
    (out, max_end)
}

// Include helper sub-implementations in modular companion files.
#[path = "commands.rs"]
mod commands;
use commands::*;

#[path = "env_grid.rs"]
mod env_grid;
use env_grid::lower_env_scope_node;
