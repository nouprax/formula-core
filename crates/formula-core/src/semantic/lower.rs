//! Stream-accurate TeX macro expansion and CST-to-Semantic IR lowering (**INV-3**).

use std::collections::{BTreeMap, HashSet};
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
    CachedScopeIr, ColPlacement, DefPatPart, DimUnit, EquationEnvSpec, EquationKindSpec,
    FontChoice, LoweredFormula, MacroDef, MacroDelta, MacroEnv, MacroReadSet, MathLevel,
    PairSpacingSpec, ProbeSpace, RowTagSpec, ScopeCost, ScopeMode, SemAtomClass, SemDim, SemLimits,
    SemanticCache, SemanticItem, SemanticKind, SemanticNode, SemanticStepCounts, StrictParseError,
    TagFormSpec, TaggingSpec, UserEnvDef, count_semantic_nodes, font_pkgs, pkg_catalog,
};

pub(super) const MAX_EXPANSIONS: usize = 10_000;
const MAX_SUBST_TOKENS: usize = 65_536;
const MAX_SUBST_BYTES: usize = 524_288;
const MAX_EXPANDED_TOKENS: usize = 262_144;
const MAX_EXPANDED_BYTES: usize = 2_097_152;
const MAX_LOWER_WORK: usize = 2_000_000;
pub(super) const MAX_NESTING: usize = 800;

#[derive(Clone, Debug, Default)]
pub(super) struct TagCurrent {
    pub(super) env: String,
    pub(super) taggable: bool,
    pub(super) explicit_tag: Option<(String, SemanticItem, bool)>,
    pub(super) no_tag: bool,
    pub(super) label: String,
    pub(super) raise: Option<SemDim>,
    pub(super) touched: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct AlignmentCtx {
    pub(super) env_kind: String,
    pub(super) is_alignment: bool,
    pub(super) is_array: bool,
    pub(super) row_idx: usize,
    pub(super) col_idx: usize,
    pub(super) cell_has_items: bool,
    pub(super) row_shove: Option<ColPlacement>,
    pub(super) row_adjust: (f32, f32, f32),
    pub(super) spanned_cols: Option<usize>,
    pub(super) col_limit: Option<usize>,
    pub(super) col_colors: Vec<Option<PaintToken>>,
    pub(super) row_color: Option<PaintToken>,
}

#[derive(Clone, Debug, Default)]
pub(super) enum EnclosingBoundary {
    #[default]
    Stop,
    CloseBrace {
        end_off: u32,
    },
    EndEnv {
        name: String,
        end_off: u32,
    },
}

#[derive(Clone, Debug)]
pub(super) struct TagScope {
    pub(super) formula_labels: HashSet<String>,
    pub(super) current: TagCurrent,
    pub(super) tag_stack: Vec<TagCurrent>,
    pub(super) top_equation: Option<EquationEnvSpec>,
    pub(super) jot_em: f32,
    pub(super) spread_stack: Vec<f32>,
    pub(super) in_empheq: bool,
    pub(super) subequations_depth: usize,
    pub(super) eqn_nestable_parent: bool,
    pub(super) eqn_nest_start: bool,
    pub(super) eqn_at_root_start: bool,
    pub(super) produced_equation_node: bool,
}

impl Default for TagScope {
    fn default() -> Self {
        Self {
            formula_labels: HashSet::new(),
            current: TagCurrent::default(),
            tag_stack: Vec::new(),
            top_equation: None,
            jot_em: 0.3,
            spread_stack: Vec::new(),
            in_empheq: false,
            subequations_depth: 0,
            eqn_nestable_parent: false,
            eqn_nest_start: false,
            eqn_at_root_start: true,
            produced_equation_node: false,
        }
    }
}

impl TagScope {
    #[inline]
    pub(super) fn current(&self) -> Option<&TagCurrent> {
        Some(&self.current)
    }

    #[inline]
    pub(super) fn current_mut(&mut self) -> Option<&mut TagCurrent> {
        Some(&mut self.current)
    }

    pub(super) fn start_env(&mut self, env: &str, taggable: bool, _numbered: bool) {
        let mut prev = std::mem::take(&mut self.current);
        let inherited_label = std::mem::take(&mut prev.label);
        self.tag_stack.push(prev);
        self.current = TagCurrent {
            env: env.to_string(),
            taggable,
            label: inherited_label,
            ..TagCurrent::default()
        };
    }

    pub(super) fn end_env(&mut self) {
        let ended_label = self.current.label.clone();
        let prev = self.tag_stack.pop().unwrap_or_default();
        self.current = prev;
        if !ended_label.is_empty() && self.current.label.is_empty() {
            self.current.label = ended_label;
            self.current.touched = true;
        }
    }

    pub(super) fn take_row_tag(&mut self) -> RowTagSpec {
        let label = std::mem::take(&mut self.current.label);
        if !label.is_empty() {
            self.formula_labels.insert(label.clone());
        }
        self.current.touched = false;
        RowTagSpec {
            explicit_tag: self.current.explicit_tag.take(),
            no_tag: std::mem::take(&mut self.current.no_tag),
            label: (!label.is_empty()).then_some(label),
            raise: self.current.raise.take(),
        }
    }

    pub(super) fn row_tag_touched(&self) -> bool {
        self.current.touched
            || self.current.explicit_tag.is_some()
            || self.current.no_tag
            || !self.current.label.is_empty()
            || self.current.raise.is_some()
    }

    pub(super) fn effective_jot(&self) -> f32 {
        self.spread_stack.last().copied().unwrap_or(self.jot_em)
    }
}

pub(super) struct StrictState {
    pub(super) first_err: Option<StrictParseError>,
    pub(super) source_len: usize,
    pub(super) fallback_err_offset: Option<usize>,
    pub(super) is_inner: bool,
    pub(super) macro_sub_count: usize,
    pub(super) user_env_open_count: usize,
    pub(super) global_prefix_pending: bool,
    pub(super) let_alias: Option<String>,
    pub(super) operator_letters: bool,
    pub(super) current_size_scale: f32,
    pub(super) colortbl_open_cells: usize,
    pub(super) colortbl_pending_cell: Option<(bool, PaintToken)>,
    pub(super) defined_cols: BTreeMap<char, (usize, String)>,
    pub(super) align_stack: Vec<AlignmentCtx>,
    pub(super) enclosing_boundary: EnclosingBoundary,
    pub(super) tag_scope: TagScope,
}

impl StrictState {
    fn new(source_len: usize) -> Self {
        Self {
            first_err: None,
            source_len,
            fallback_err_offset: None,
            is_inner: false,
            macro_sub_count: 0,
            user_env_open_count: 0,
            global_prefix_pending: false,
            let_alias: None,
            operator_letters: false,
            current_size_scale: 1.0,
            colortbl_open_cells: 0,
            colortbl_pending_cell: None,
            defined_cols: BTreeMap::new(),
            align_stack: Vec::new(),
            enclosing_boundary: EnclosingBoundary::Stop,
            tag_scope: TagScope::default(),
        }
    }
}

/// Cumulative expansion & work budget shared across an entire `lower_cst` pass so
/// recursive or branching macros/user-environments cannot amplify exponentially.
#[derive(Default)]
pub(super) struct LowerBudget {
    pub(super) expansions: usize,
    pub(super) expanded_tokens: usize,
    pub(super) expanded_bytes: usize,
    pub(super) work_steps: usize,
    pub(super) mhchem_tex_written: usize,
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
    lower_cst_with_env(root, MacroEnv::new(), cache)
}

/// Lowers a CST root starting from a pre-populated [`MacroEnv`] (e.g. `\ref` tag text).
pub(crate) fn lower_cst_with_env(
    root: &Arc<CstNode>,
    mut env: MacroEnv,
    cache: &mut SemanticCache,
) -> (Arc<SemanticNode>, Vec<ParseIssue>, SemanticStepCounts) {
    crate::stack::run(|calls| async move {
        let mut counts = SemanticStepCounts::default();
        let mut budget = LowerBudget::default();
        let mode = ScopeMode::default();
        let out = lower_scope_cached(
            &calls,
            root,
            0,
            mode,
            &mut env,
            cache,
            &mut counts,
            &mut budget,
            0,
            true,
        )
        .await;
        let issues = out.issues.iter().cloned().collect();
        (out.node, issues, counts)
    })
}

/// Strict MathJax-compatible batch compilation of `latex` using `engine` state.
pub(crate) fn compile_cst_strict(
    latex: &str,
    display: bool,
    engine: &mut pkg_catalog::EngineState,
) -> Result<LoweredFormula, StrictParseError> {
    let (cst_root, _) = crate::cst::parse_cst(latex);
    let total_len = latex.len() as u32;
    crate::stack::run(|calls| async move {
        let mut cache = SemanticCache::new();
        let mut counts = SemanticStepCounts::default();
        let mut budget = LowerBudget::default();
        let mut working_env = engine.env.clone();
        let mut strict_state = StrictState::new(latex.len());

        let mut root_items = {
            let mut ctx = LowerCtx {
                calls: calls.clone(),
                env: &mut working_env,
                local_delta: MacroDelta::default(),
                global_delta: MacroDelta::default(),
                read_set: MacroReadSet::default(),
                rel_issues: Vec::new(),
                cache: &mut cache,
                counts: &mut counts,
                budget: &mut budget,
                depth: 0,
                max_abs_depth: 0,
                scope_abs_base: 0,
                local_size_scale: None,
                at_table_cell_top: false,
                engine: Some(engine),
                strict: Some(&mut strict_state),
            };
            let mut stream_items = Vec::with_capacity(cst_root.children.len() + 4);
            flatten_cst_for_strict(&cst_root.children, 0, &mut stream_items);
            let mut stream = TokenStream::from_items_with_end(stream_items, 0);
            let mode = ScopeMode::default();
            lower_stream_until_scoped(&mut stream, mode, &mut ctx, StopCond::None, false)
                .await
                .0
        };

        if let Some(err) = strict_state.first_err.take() {
            return Err(err);
        }

        // Enforce `EquationsNotWhole`: a display equation environment must be the whole formula.
        if strict_state.tag_scope.top_equation.is_some()
            && strict_state.tag_scope.produced_equation_node
            && root_items.len() > 1
        {
            return Err(StrictParseError {
                id: "EquationsNotWhole",
                message: "a numbered environment must be the whole formula".into(),
                offset: latex.len(),
            });
        }

        // Bare display formula with `\tag`, `\notag`, `\label`, or `\raisetag`:
        // finalize into `EquationKindSpec::Display` (`tags.rs:finalize` / `en_tag`).
        if strict_state.tag_scope.top_equation.is_none()
            && display
            && strict_state.tag_scope.current.env.is_empty()
            && strict_state.tag_scope.row_tag_touched()
        {
            let spec = strict_state.tag_scope.take_row_tag();
            let form = engine.current_tag_form();
            strict_state.tag_scope.top_equation = Some(EquationEnvSpec {
                kind: EquationKindSpec::Display,
                numbered: false,
                spacing: PairSpacingSpec::Natural,
                tags_left: false,
                sub_numbered: strict_state.tag_scope.subequations_depth > 0,
                table: None,
                tags: vec![spec],
                tag_forms: vec![form],
                shoves: Vec::new(),
            });
        }

        // Guarantee span invariant (`root.src_len == total_len`) on all root items!
        for it in &mut root_items {
            if it.rel_src_start.saturating_add(it.src_len) > total_len {
                let clamped_start = it.rel_src_start.min(total_len);
                let clamped_len = it.src_len.min(total_len.saturating_sub(clamped_start));
                *it = rebase_item_span(it.clone(), clamped_start, clamped_len);
            }
        }

        let root = Arc::new(SemanticNode::new(
            total_len,
            SemanticKind::Row {
                items: root_items.into(),
                is_brace_scope: false,
                edit_zone: false,
            },
        ));

        let tagging = TaggingSpec {
            form: engine.current_tag_form(),
            number_template: engine.number_template(),
            side_left: engine.side_left(),
        };

        Ok(LoweredFormula {
            root,
            equation: strict_state.tag_scope.top_equation.take(),
            tagging,
            env_after: engine.env.clone(),
        })
    })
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
pub(super) async fn lower_scope_cached(
    calls: &crate::stack::Calls,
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
    #[allow(clippy::too_many_arguments)]
    fn frame<'f>(
        calls: &'f crate::stack::Calls,
        cst_node: &'f Arc<CstNode>,
        abs_offset: u32,
        mode: ScopeMode,
        caller_env: &'f mut MacroEnv,
        cache: &'f mut SemanticCache,
        counts: &'f mut SemanticStepCounts,
        budget: &'f mut LowerBudget,
        depth: usize,
        is_root: bool,
        out: crate::stack::Out<ScopeOut>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(
                lower_scope_cached_inner(
                    calls, cst_node, abs_offset, mode, caller_env, cache, counts, budget, depth,
                    is_root,
                )
                .await,
            )
        })
    }
    calls
        .call_with(|out| {
            frame(
                calls, cst_node, abs_offset, mode, caller_env, cache, counts, budget, depth,
                is_root, out,
            )
        })
        .await
}

#[allow(clippy::too_many_arguments)]
async fn lower_scope_cached_inner(
    calls: &crate::stack::Calls,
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
        && let Some(hit) = cache.probe(cst_node, mode, caller_env, depth, MAX_NESTING)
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
        calls: calls.clone(),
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
        local_size_scale: None,
        at_table_cell_top: false,
        engine: None,
        strict: None,
    };

    let node = match cst_node.kind {
        NodeKind::Root | NodeKind::EnvCell => {
            let items = lower_element_slice(&cst_node.children, 0, mode, &mut ctx).await;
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
            let items = lower_element_slice(inner, 1, mode, &mut ctx).await;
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
            let items = lower_element_slice(inner, 11, mode, &mut ctx).await;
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
        NodeKind::EnvScope => lower_env_scope_node(cst_node, mode, &mut ctx).await,
        NodeKind::EnvRow => {
            let items = lower_element_slice(&cst_node.children, 0, mode, &mut ctx).await;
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
            let inner_items = lower_malformed_best_effort(cst_node, mode, &mut ctx).await;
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
                cst_node: Arc::clone(cst_node),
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

async fn lower_malformed_best_effort(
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
    lower_element_slice(&cst_node.children[start_idx..], base_rel, mode, ctx).await
}

/// Flattens `CmdScope` and `MalformedScope` nodes in `elems` into stream order while
/// preserving balanced `BraceScope` and `EnvScope` nodes with exact `rel_start` offsets.
pub(super) fn flatten_cst_for_strict(
    elems: &[CstElement],
    base_rel: u32,
    out: &mut Vec<StreamItem>,
) {
    let mut stack: Vec<(&[CstElement], usize, u32)> = vec![(elems, 0, base_rel)];
    while let Some((slice, idx, cur)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let el = &slice[*idx];
        let start = *cur;
        let len = el.text_len();
        *cur = start.saturating_add(len);
        *idx += 1;
        match el {
            CstElement::Node(n)
                if matches!(n.kind, NodeKind::CmdScope | NodeKind::MalformedScope) =>
            {
                stack.push((&n.children, 0, start));
            }
            _ => {
                out.push(StreamItem::Cst {
                    elem: el.clone(),
                    rel_start: start,
                    src_len: len,
                });
            }
        }
    }
}

/// Rebases a [`SemanticItem`] to `(new_rel_start, new_src_len)` while maintaining
/// `item.node.src_len == item.src_len` and `child.rel_src_start + child.src_len <= parent.src_len`.
pub(super) fn rebase_item_span(
    item: SemanticItem,
    new_rel_start: u32,
    new_src_len: u32,
) -> SemanticItem {
    if item.node.src_len == new_src_len {
        return SemanticItem {
            rel_src_start: new_rel_start,
            src_len: new_src_len,
            node: item.node,
        };
    }
    let remapped = remap_synthetic_node(&item.node, new_src_len);
    SemanticItem {
        rel_src_start: new_rel_start,
        src_len: new_src_len,
        node: remapped,
    }
}

pub(super) struct SavedLocalGroup {
    saved_env: MacroEnv,
    saved_local: MacroDelta,
    saved_global: MacroDelta,
    saved_size_scale: Option<EmUnit>,
}

pub(super) struct LowerCtx<'a, 'b> {
    pub(super) calls: crate::stack::Calls,
    pub(super) env: &'a mut MacroEnv,
    pub(super) local_delta: MacroDelta,
    pub(super) global_delta: MacroDelta,
    pub(super) read_set: MacroReadSet,
    pub(super) rel_issues: Vec<ParseIssue>,
    pub(super) cache: &'b mut SemanticCache,
    pub(super) counts: &'b mut SemanticStepCounts,
    pub(super) budget: &'b mut LowerBudget,
    pub(super) depth: usize,
    pub(super) max_abs_depth: usize,
    pub(super) scope_abs_base: u32,
    pub(super) local_size_scale: Option<EmUnit>,
    pub(super) at_table_cell_top: bool,
    pub(super) engine: Option<&'b mut pkg_catalog::EngineState>,
    pub(super) strict: Option<&'b mut StrictState>,
}

impl LowerCtx<'_, '_> {
    #[inline]
    pub(super) fn is_strict(&self) -> bool {
        self.strict.is_some()
    }

    #[inline]
    pub(super) fn has_strict_err(&self) -> bool {
        self.strict.as_ref().is_some_and(|s| s.first_err.is_some())
    }

    pub(super) fn record_strict_error(&mut self, err: StrictParseError) {
        if let Some(s) = self.strict.as_deref_mut()
            && s.first_err.is_none()
        {
            s.first_err = Some(err);
        }
    }

    pub(super) fn strict_err_at(
        &mut self,
        id: &'static str,
        msg: impl Into<String>,
        offset: usize,
    ) {
        if let Some(s) = self.strict.as_deref_mut() {
            if s.first_err.is_none() {
                let clamped = offset.min(s.source_len);
                s.first_err = Some(StrictParseError {
                    id,
                    message: msg.into(),
                    offset: clamped,
                });
            }
        } else {
            let rel = (offset as u32).saturating_sub(self.scope_abs_base);
            self.issue(id, msg, rel, 0);
        }
    }

    pub(super) fn strict_err(
        &mut self,
        id: &'static str,
        msg: impl Into<String>,
        rel_off: u32,
        len: u32,
    ) {
        if let Some(s) = self.strict.as_deref_mut() {
            if s.first_err.is_none() {
                let offset = if let Some(fb) = s.fallback_err_offset {
                    fb.min(s.source_len)
                } else {
                    (self
                        .scope_abs_base
                        .saturating_add(rel_off)
                        .saturating_add(len) as usize)
                        .min(s.source_len)
                };
                s.first_err = Some(StrictParseError {
                    id,
                    message: msg.into(),
                    offset,
                });
            }
        } else {
            self.issue(id, msg, rel_off, len);
        }
    }

    pub(super) fn physics_opts(&self) -> (bool, bool) {
        self.engine
            .as_ref()
            .map_or((false, false), |e| e.physics_opts())
    }

    pub(super) fn amscd_opts(&self) -> (String, String, String, String, bool) {
        self.engine.as_ref().map_or_else(
            || {
                (
                    "0.5em".into(),
                    "0.5em".into(),
                    "2.75em".into(),
                    "1.8em".into(),
                    false,
                )
            },
            |e| e.amscd_opts(),
        )
    }

    pub(super) fn max_buffer(&self) -> usize {
        self.engine.as_ref().map_or(5 * 1024, |e| e.max_buffer())
    }

    pub(super) fn check_max_macros(&mut self, is_macro: bool, abs_offset: usize) -> bool {
        let Some(max) = self.engine.as_ref().map(|e| e.max_macros()) else {
            return true;
        };
        if let Some(s) = self.strict.as_deref_mut() {
            s.macro_sub_count = s.macro_sub_count.saturating_add(1);
            if s.macro_sub_count > max {
                if s.first_err.is_none() {
                    let (id, message) = if is_macro {
                        (
                            "MaxMacroSub1",
                            "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                        )
                    } else {
                        (
                            "MaxMacroSub2",
                            "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
                        )
                    };
                    s.first_err = Some(StrictParseError {
                        id,
                        message: message.into(),
                        offset: abs_offset.min(s.source_len),
                    });
                }
                return false;
            }
        }
        true
    }

    pub(super) fn check_buffer_len(&mut self, len: usize, abs_offset: usize) -> bool {
        let max = self.max_buffer();
        if self.is_strict() && len > max {
            self.strict_err_at(
                "MaxBufferSize",
                "MathJax internal buffer size exceeded; is there a recursive macro call?",
                abs_offset,
            );
            return false;
        }
        true
    }

    pub(super) fn set_global_prefix(&mut self) {
        if let Some(s) = self.strict.as_deref_mut() {
            s.global_prefix_pending = true;
        }
    }

    pub(super) fn take_global_prefix(&mut self) -> bool {
        if let Some(s) = self.strict.as_deref_mut() {
            std::mem::take(&mut s.global_prefix_pending)
        } else {
            false
        }
    }

    pub(super) fn check_eqn_env(&mut self, inner_is_nestable: bool, abs_offset: usize) -> bool {
        let Some(s) = self.strict.as_deref_mut() else {
            return true;
        };
        let in_brace_or_left = s
            .align_stack
            .last()
            .is_some_and(|a| matches!(a.env_kind.as_str(), "{" | "\\left"));
        let allowed = !in_brace_or_left
            && ((s.tag_scope.eqn_nestable_parent && inner_is_nestable)
                || s.tag_scope.eqn_nest_start
                || (!s.is_inner && s.tag_scope.eqn_at_root_start));
        if !allowed {
            if s.first_err.is_none() {
                s.first_err = Some(StrictParseError {
                    id: "ErroneousNestingEq",
                    message: "Erroneous nesting of equation structures".into(),
                    offset: abs_offset.min(s.source_len),
                });
            }
            return false;
        }
        true
    }

    pub(super) fn probe_macro(&mut self, name: &str) -> Option<MacroDef> {
        if self.engine.is_some() && name.starts_with('@') {
            return self
                .local_delta
                .macros
                .get(name)
                .cloned()
                .filter(|d| !d.is_undefined_tombstone());
        }
        if let Some(eng) = self.engine.as_ref() {
            let found = eng.env.lookup_macro(name).cloned();
            return found.filter(|d| !d.is_undefined_tombstone());
        }
        let found = self.env.lookup_macro(name).cloned();
        if !self.local_delta.macros.contains_key(name) {
            self.read_set.record(
                ProbeSpace::Macro,
                name,
                found.as_ref().map(|d| d.def_hash128),
            );
        }
        found.filter(|d| !d.is_undefined_tombstone())
    }

    pub(super) fn probe_env(&mut self, name: &str) -> Option<UserEnvDef> {
        if let Some(eng) = self.engine.as_ref() {
            return eng.env.lookup_env(name).cloned();
        }
        let found = self.env.lookup_env(name).cloned();
        if !self.local_delta.envs.contains_key(name) {
            self.read_set
                .record(ProbeSpace::Env, name, found.as_ref().map(|d| d.def_hash128));
        }
        found
    }

    pub(super) fn probe_color(&mut self, name: &str) -> Option<PaintToken> {
        if let Some(eng) = self.engine.as_ref() {
            return eng.env.lookup_color(name).map(|(tok, _)| tok);
        }
        let found = self.env.lookup_color(name);
        if !self.local_delta.colors.contains_key(name) {
            self.read_set
                .record(ProbeSpace::Color, name, found.map(|(_, h)| h));
        }
        found.map(|(tok, _)| tok)
    }

    pub(super) fn install_macro(&mut self, name: String, def: MacroDef, is_global: bool) {
        let is_global = is_global || self.take_global_prefix();
        if self.engine.is_some() && name.starts_with('@') {
            self.local_delta.macros.insert(name, def);
            return;
        }
        if let Some(eng) = self.engine.as_deref_mut() {
            eng.define_macro_scoped(name, def, is_global);
            *self.env = eng.env.clone();
            return;
        }
        self.env.define_macro(name.clone(), def.clone());
        self.local_delta.macros.insert(name.clone(), def.clone());
        if is_global {
            self.global_delta.macros.insert(name, def);
        }
    }

    pub(super) fn install_env(&mut self, name: String, def: UserEnvDef, is_global: bool) {
        let is_global = is_global || self.take_global_prefix();
        if let Some(eng) = self.engine.as_deref_mut() {
            eng.define_env_scoped(name, def, is_global);
            *self.env = eng.env.clone();
            return;
        }
        self.env.define_env(name.clone(), def.clone());
        self.local_delta.envs.insert(name.clone(), def.clone());
        if is_global {
            self.global_delta.envs.insert(name, def);
        }
    }

    pub(super) fn install_color(&mut self, name: String, paint: PaintToken) {
        if let Some(eng) = self.engine.as_deref_mut() {
            eng.define_color_scoped(name, paint);
            *self.env = eng.env.clone();
            return;
        }
        self.env.define_color(name.clone(), paint);
        if let Some(entry) = self.env.lookup_color(&name) {
            self.local_delta.colors.insert(name.clone(), entry);
            self.global_delta.colors.insert(name, entry);
        }
    }

    pub(super) fn sync_env_from_engine(&mut self) {
        if let Some(eng) = self.engine.as_ref() {
            *self.env = eng.env.clone();
        }
    }

    pub(super) fn issue(
        &mut self,
        code: &'static str,
        reason: impl Into<String>,
        rel_off: u32,
        len: u32,
    ) {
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

    pub(super) fn enter_local_group(&mut self) -> SavedLocalGroup {
        SavedLocalGroup {
            saved_env: self.env.clone(),
            saved_local: self.local_delta.clone(),
            saved_global: std::mem::take(&mut self.global_delta),
            saved_size_scale: self.local_size_scale,
        }
    }

    pub(super) fn exit_local_group(&mut self, mut saved: SavedLocalGroup) {
        self.local_size_scale = saved.saved_size_scale;
        let inner_global = std::mem::replace(&mut self.global_delta, saved.saved_global);
        if self.engine.is_some() {
            // In strict MathJax mode, `{...}` groups do NOT undo `\def`/`\newcommand`/`\let`,
            // while internal `@`-prefixed subscope markers restore cleanly!
            self.local_delta = saved.saved_local;
            self.sync_env_from_engine();
            return;
        }
        *self.env = saved.saved_env;
        if inner_global.has_entries() {
            self.env.merge_from(&inner_global);
            self.global_delta.merge_from(&inner_global);
            saved.saved_local.merge_from(&inner_global);
        }
        self.local_delta = saved.saved_local;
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
pub(super) enum StreamItem {
    Cst {
        elem: CstElement,
        rel_start: u32,
        src_len: u32,
    },
    Expanded {
        tok: CstToken,
        rel_start: u32,
        src_len: u32,
        origin_start: u32,
        origin_end: u32,
    },
}

impl StreamItem {
    pub(super) fn rel_start(&self) -> u32 {
        match self {
            Self::Cst { rel_start, .. } | Self::Expanded { rel_start, .. } => *rel_start,
        }
    }

    pub(super) fn src_len(&self) -> u32 {
        match self {
            Self::Cst { src_len, .. } | Self::Expanded { src_len, .. } => *src_len,
        }
    }

    pub(super) fn abs_start(&self, scope_abs_base: u32) -> u32 {
        match self {
            Self::Cst { rel_start, .. } => scope_abs_base.saturating_add(*rel_start),
            Self::Expanded { origin_start, .. } => *origin_start,
        }
    }

    pub(super) fn abs_end(&self, scope_abs_base: u32) -> u32 {
        match self {
            Self::Cst {
                rel_start, src_len, ..
            } => scope_abs_base
                .saturating_add(*rel_start)
                .saturating_add(*src_len),
            Self::Expanded { origin_end, .. } => *origin_end,
        }
    }

    pub(super) fn byte_len(&self) -> usize {
        match self {
            Self::Cst { src_len, .. } => *src_len as usize,
            Self::Expanded { tok, .. } => tok.as_str().len(),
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
                origin_start,
                origin_end,
            } => Self::Expanded {
                tok,
                rel_start: rel_start.saturating_sub(base),
                src_len,
                origin_start,
                origin_end,
            },
        }
    }

    pub(super) fn as_token(&self) -> Option<&CstToken> {
        match self {
            Self::Cst {
                elem: CstElement::Token(t),
                ..
            } => Some(t),
            Self::Expanded { tok, .. } => Some(tok),
            _ => None,
        }
    }

    pub(super) fn is_ws_or_comment(&self) -> bool {
        self.as_token()
            .is_some_and(|t| matches!(t.kind(), TokenKind::Whitespace | TokenKind::Comment))
    }
}

pub(super) struct TokenStream {
    /// Stored in **reverse** order so `pop()` / `push()` at the front is $O(1)$!
    pub(super) rev_queue: Vec<StreamItem>,
    pub(super) last_abs_end: u32,
    pub(super) scope_abs_base: u32,
}

impl TokenStream {
    pub(super) fn from_items(items: Vec<StreamItem>) -> Self {
        Self::from_items_with_end(items, 0)
    }

    pub(super) fn from_items_with_end(items: Vec<StreamItem>, initial_abs_end: u32) -> Self {
        Self {
            rev_queue: items.into_iter().rev().collect(),
            last_abs_end: initial_abs_end,
            scope_abs_base: 0,
        }
    }

    pub(super) fn from_elements(elems: &[CstElement], base_rel: u32) -> Self {
        Self::from_elements_with_abs(elems, base_rel, 0)
    }

    pub(super) fn from_elements_with_abs(
        elems: &[CstElement],
        base_rel: u32,
        scope_abs_base: u32,
    ) -> Self {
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
        Self {
            rev_queue,
            last_abs_end: scope_abs_base.saturating_add(base_rel),
            scope_abs_base,
        }
    }

    pub(super) fn from_expanded_tokens(toks: &[CstToken], rel_start: u32, src_len: u32) -> Self {
        Self::from_expanded_tokens_with_origin(
            toks,
            rel_start,
            src_len,
            rel_start,
            rel_start.saturating_add(src_len),
        )
    }

    pub(super) fn from_expanded_tokens_with_origin(
        toks: &[CstToken],
        rel_start: u32,
        src_len: u32,
        origin_start: u32,
        origin_end: u32,
    ) -> Self {
        let mut rev_queue = Vec::with_capacity(toks.len());
        for tok in toks.iter().rev() {
            rev_queue.push(StreamItem::Expanded {
                tok: tok.clone(),
                rel_start,
                src_len,
                origin_start,
                origin_end,
            });
        }
        Self {
            rev_queue,
            last_abs_end: origin_end,
            scope_abs_base: 0,
        }
    }

    #[inline]
    pub(super) fn peek(&self) -> Option<&StreamItem> {
        self.rev_queue.last()
    }

    #[inline]
    pub(super) fn next(&mut self) -> Option<StreamItem> {
        let item = self.rev_queue.pop()?;
        self.last_abs_end = item.abs_end(self.scope_abs_base);
        Some(item)
    }

    #[inline]
    pub(super) fn push_front(&mut self, item: StreamItem) {
        self.rev_queue.push(item);
    }

    pub(super) fn push_cst_elements(&mut self, elems: &[CstElement], base_rel: u32) {
        let mut offsets = Vec::with_capacity(elems.len());
        let mut cur = base_rel;
        for el in elems {
            let len = el.text_len();
            offsets.push((cur, len));
            cur = cur.saturating_add(len);
        }
        for (el, (rel_start, src_len)) in elems.iter().rev().zip(offsets.into_iter().rev()) {
            self.rev_queue.push(StreamItem::Cst {
                elem: el.clone(),
                rel_start,
                src_len,
            });
        }
    }

    pub(super) fn push_expanded_tokens(&mut self, toks: &[CstToken], rel_start: u32, src_len: u32) {
        let origin_start = self.scope_abs_base.saturating_add(rel_start);
        let origin_end = origin_start.saturating_add(src_len);
        self.push_expanded_tokens_with_origin(toks, rel_start, src_len, origin_start, origin_end);
    }

    pub(super) fn push_expanded_tokens_with_origin(
        &mut self,
        toks: &[CstToken],
        rel_start: u32,
        src_len: u32,
        origin_start: u32,
        origin_end: u32,
    ) {
        for tok in toks.iter().rev() {
            self.rev_queue.push(StreamItem::Expanded {
                tok: tok.clone(),
                rel_start,
                src_len,
                origin_start,
                origin_end,
            });
        }
    }

    pub(super) fn skip_ws_and_comments(&mut self) {
        while self.peek().is_some_and(StreamItem::is_ws_or_comment) {
            self.next();
        }
    }

    pub(super) fn err_offset(&self, ctx: &LowerCtx<'_, '_>) -> usize {
        if let Some(s) = ctx.strict.as_ref()
            && let Some(fb) = s.fallback_err_offset
        {
            return fb.min(s.source_len);
        }
        self.last_abs_end as usize
    }

    pub(super) fn remaining_byte_len(&self) -> usize {
        self.rev_queue.iter().map(StreamItem::byte_len).sum()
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

async fn lower_element_slice(
    elems: &[CstElement],
    base_rel: u32,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
) -> Vec<SemanticItem> {
    let mut stream = TokenStream::from_elements_with_abs(elems, base_rel, ctx.scope_abs_base);
    lower_stream_until_scoped(&mut stream, mode, ctx, StopCond::None, false)
        .await
        .0
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum StopCond {
    None,
    RightDelim,
    OfKeyword,
    OverKeyword,
    TableCell,
}

#[derive(Debug)]
pub(super) enum StopReason {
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
    CellSep {
        abs_end: u32,
    },
    RowBreak {
        extra_space: Option<SemDim>,
        abs_end: u32,
    },
    HLine {
        kind: crate::semantic::StrokeKind,
        abs_end: u32,
    },
    Intertext {
        text: String,
        abs_end: u32,
        cs_display: String,
    },
}

async fn lower_stream_until(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason) {
    let (items, reason, _) = lower_stream_until_scoped(stream, mode, ctx, stop, true).await;
    (items, reason)
}

async fn lower_stream_until_mode(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    lower_stream_until_scoped(stream, mode, ctx, stop, true).await
}

pub(super) async fn lower_stream_until_scoped(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
    bump_depth: bool,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    fn frame<'f, 'a, 'b>(
        calls: &crate::stack::Calls,
        stream: &'f mut TokenStream,
        mode: ScopeMode,
        ctx: &'f mut LowerCtx<'a, 'b>,
        stop: StopCond,
        bump_depth: bool,
        out: crate::stack::Out<(Vec<SemanticItem>, StopReason, ScopeMode)>,
    ) -> crate::stack::Frame<'f> {
        calls.frame(|| async move {
            out.set(lower_stream_until_body(stream, mode, ctx, stop, bump_depth).await)
        })
    }
    let calls = ctx.calls.clone();
    calls
        .call_with(|out| frame(&calls, stream, mode, ctx, stop, bump_depth, out))
        .await
}

async fn lower_stream_until_body(
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
    bump_depth: bool,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    if stream.scope_abs_base == 0 && ctx.scope_abs_base > 0 {
        stream.scope_abs_base = ctx.scope_abs_base;
        if stream.last_abs_end == 0 {
            stream.last_abs_end = ctx.scope_abs_base;
        }
    }
    if bump_depth {
        if ctx.depth >= MAX_NESTING {
            ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth + 1);
            if ctx.is_strict() {
                let off = stream.err_offset(ctx);
                ctx.strict_err_at("MaxNesting", "TeX capacity exceeded, sorry", off);
                return (Vec::new(), StopReason::Eof, mode);
            }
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
    } else if ctx.depth > MAX_NESTING {
        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
        if ctx.is_strict() {
            let off = stream.err_offset(ctx);
            ctx.strict_err_at("MaxNesting", "TeX capacity exceeded, sorry", off);
            return (Vec::new(), StopReason::Eof, mode);
        }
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
    let res = lower_stream_until_inner(stream, mode, ctx, stop).await;
    if bump_depth {
        ctx.depth -= 1;
    }
    res
}

struct ExpandedGroupFrame {
    user_env_name: Option<String>,
    outer_stream: Option<TokenStream>,
    parent_items: Vec<SemanticItem>,
    parent_infix: Option<(Vec<SemanticItem>, PendingInfix)>,
    parent_mode: ScopeMode,
    parent_size_scale: f32,
    parent_op_letters: bool,
    parent_is_inner: bool,
    parent_eqn_flags: (bool, bool, bool),
    saved_env: MacroEnv,
    saved_local: MacroDelta,
    saved_global: MacroDelta,
    saved_local_sz: Option<EmUnit>,
    group_rel_start: u32,
    group_src_len: u32,
    in_text: bool,
}

struct SavedApartClose {
    outer_stream: TokenStream,
    env_name: String,
    end_rel: u32,
    end_abs_end: u32,
}

fn normalize_control_char_name(raw_suffix: &str) -> &str {
    match raw_suffix {
        "" | " " | "\n" | "\r" | "\u{2028}" | "\u{2029}" => " ",
        other => other,
    }
}

async fn lower_stream_until_inner(
    stream: &mut TokenStream,
    mut mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    stop: StopCond,
) -> (Vec<SemanticItem>, StopReason, ScopeMode) {
    let mut items: Vec<SemanticItem> = Vec::new();
    let mut infix: Option<(Vec<SemanticItem>, PendingInfix)> = None;
    let mut stop_reason = StopReason::Eof;
    let mut group_stack: Vec<ExpandedGroupFrame> = Vec::new();
    let mut apart_stack: Vec<SavedApartClose> = Vec::new();
    let initial_mode = mode;

    loop {
        if ctx.has_strict_err() {
            break;
        }
        if let Some(s) = ctx.strict.as_deref_mut() {
            if ctx.depth == 0 && group_stack.is_empty() && !items.is_empty() {
                s.tag_scope.eqn_at_root_start = false;
            }
            if let Some(al) = s.align_stack.last_mut()
                && group_stack.is_empty()
                && !items.is_empty()
            {
                al.cell_has_items = true;
            }
        }

        let Some(item) = stream.next() else {
            if let Some(apart) = apart_stack.pop() {
                *stream = apart.outer_stream;
                finish_strict_end_env(
                    &apart.env_name,
                    apart.end_rel,
                    apart.end_abs_end,
                    stream,
                    &mut mode,
                    ctx,
                    &mut group_stack,
                    &mut items,
                    &mut infix,
                )
                .await;
                continue;
            }
            let Some(mut frame) = group_stack.pop() else {
                break;
            };
            if ctx.is_strict() && frame.outer_stream.is_none() {
                if let Some(s) = ctx.strict.as_deref_mut() {
                    let _ = s.align_stack.pop();
                    while group_stack.pop().is_some() {
                        let _ = s.align_stack.pop();
                    }
                }
                if let Some(uenv_name) = frame.user_env_name {
                    report_unclosed_user_env_at_boundary(&uenv_name, stream, ctx);
                } else {
                    report_unclosed_brace_at_boundary(stream, ctx);
                }
                break;
            }
            ctx.depth = ctx.depth.saturating_sub(1);
            if let Some((num_items, inf)) = infix.take() {
                let den_items = std::mem::take(&mut items);
                items.push(build_infix_frac_item(num_items, den_items, inf, ctx));
            }
            let sub_items = std::mem::take(&mut items);
            let inner_global = std::mem::replace(&mut ctx.global_delta, frame.saved_global);
            if let Some(outer) = frame.outer_stream {
                *stream = outer;
            }
            ctx.local_size_scale = frame.saved_local_sz;
            if ctx.is_strict() {
                ctx.local_delta = frame.saved_local;
                ctx.sync_env_from_engine();
                if let Some(s) = ctx.strict.as_deref_mut() {
                    s.current_size_scale = frame.parent_size_scale;
                    s.operator_letters = frame.parent_op_letters;
                    s.is_inner = frame.parent_is_inner;
                    s.tag_scope.eqn_nest_start = frame.parent_eqn_flags.0;
                    s.tag_scope.eqn_nestable_parent = frame.parent_eqn_flags.1;
                    s.tag_scope.eqn_at_root_start = frame.parent_eqn_flags.2;
                }
            } else {
                *ctx.env = frame.saved_env;
                if inner_global.has_entries() {
                    ctx.env.merge_from(&inner_global);
                    ctx.global_delta.merge_from(&inner_global);
                    frame.saved_local.merge_from(&inner_global);
                }
                ctx.local_delta = frame.saved_local;
            }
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
                let scripted = attach_trailing_scripts(base_item, stream, mode, ctx).await;
                items.push(scripted);
            }
            continue;
        };

        let item_start = item.rel_start();
        let item_len = item.src_len();
        let item_abs_start = item.abs_start(ctx.scope_abs_base);
        let item_abs_end = item.abs_end(ctx.scope_abs_base);
        let is_expanded = matches!(item, StreamItem::Expanded { .. });

        match item {
            StreamItem::Cst {
                elem: CstElement::Node(cst_sub),
                rel_start,
                src_len,
            } => {
                if ctx.is_strict() {
                    lower_strict_cst_node(
                        &cst_sub,
                        rel_start,
                        src_len,
                        stream,
                        mode,
                        ctx,
                        &mut items,
                        group_stack.is_empty(),
                    )
                    .await;
                    continue;
                }

                if mode.in_text {
                    let calls = ctx.calls.clone();
                    let sub_out = lower_scope_cached(
                        &calls,
                        &cst_sub,
                        ctx.scope_abs_base.saturating_add(rel_start),
                        mode,
                        ctx.env,
                        ctx.cache,
                        ctx.counts,
                        ctx.budget,
                        ctx.depth + 1,
                        false,
                    )
                    .await;
                    ctx.merge_child_scope(&sub_out);
                    items.push(SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: sub_out.node,
                    });
                    continue;
                }

                let calls = ctx.calls.clone();
                let sub_out = lower_scope_cached(
                    &calls,
                    &cst_sub,
                    ctx.scope_abs_base.saturating_add(rel_start),
                    mode,
                    ctx.env,
                    ctx.cache,
                    ctx.counts,
                    ctx.budget,
                    ctx.depth + 1,
                    false,
                )
                .await;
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
                let scripted = attach_trailing_scripts(base_item, stream, mode, ctx).await;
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
                ..
            } => {
                // In strict mode, `{` and `}` push/pop live frames on `group_stack` without
                // scoping `\def`/`\newcommand`/`\let`, while `\begingroup`/`\endgroup` are
                // ordinary commands dispatched to `EngineState`.
                if ctx.is_strict() {
                    if tok.kind() == TokenKind::OpenBrace {
                        if mode.in_text
                            && !ctx.engine.as_ref().is_some_and(|e| e.textmacros_active())
                        {
                            // Base `\text` without `textmacros`: `{...}` groups plain text silently.
                        }
                        if ctx.depth >= MAX_NESTING {
                            ctx.strict_err_at(
                                "MaxMacroSub1",
                                "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                                item_abs_end as usize,
                            );
                            break;
                        }
                        let (
                            parent_size_scale,
                            parent_op_letters,
                            parent_is_inner,
                            parent_eqn_flags,
                        ) = ctx.strict.as_deref_mut().map_or(
                            (1.0, false, false, (false, false, false)),
                            |s| {
                                if !items.is_empty()
                                    && let Some(al) = s.align_stack.last_mut()
                                {
                                    al.cell_has_items = true;
                                }
                                s.align_stack.push(AlignmentCtx {
                                    env_kind: "{".into(),
                                    ..AlignmentCtx::default()
                                });
                                let pin = std::mem::replace(&mut s.is_inner, true);
                                let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, false);
                                let pnp =
                                    std::mem::replace(&mut s.tag_scope.eqn_nestable_parent, false);
                                let prs =
                                    std::mem::replace(&mut s.tag_scope.eqn_at_root_start, false);
                                (
                                    s.current_size_scale,
                                    s.operator_letters,
                                    pin,
                                    (pns, pnp, prs),
                                )
                            },
                        );
                        ctx.depth += 1;
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                        group_stack.push(ExpandedGroupFrame {
                            user_env_name: None,
                            outer_stream: None,
                            parent_items: std::mem::take(&mut items),
                            parent_infix: infix.take(),
                            parent_mode: mode,
                            parent_size_scale,
                            parent_op_letters,
                            parent_is_inner,
                            parent_eqn_flags,
                            saved_env: MacroEnv::new(),
                            saved_local: ctx.local_delta.clone(),
                            saved_global: MacroDelta::default(),
                            saved_local_sz: ctx.local_size_scale,
                            group_rel_start: rel_start,
                            group_src_len: src_len,
                            in_text: mode.in_text,
                        });
                        continue;
                    }
                    if tok.kind() == TokenKind::CloseBrace {
                        let Some(frame) = group_stack.pop() else {
                            ctx.strict_err_at(
                                "ExtraCloseMissingOpen",
                                "Extra close brace or missing open brace",
                                item_abs_end as usize,
                            );
                            break;
                        };
                        if frame.user_env_name.is_some() {
                            ctx.strict_err_at(
                                "ExtraCloseMissingOpen",
                                "Extra close brace or missing open brace",
                                item_abs_end as usize,
                            );
                            break;
                        }
                        ctx.depth = ctx.depth.saturating_sub(1);
                        if let Some((num_items, inf)) = infix.take() {
                            let den_items = std::mem::take(&mut items);
                            items.push(build_infix_frac_item(num_items, den_items, inf, ctx));
                        }
                        let mut sub_items = std::mem::take(&mut items);
                        ctx.local_delta = frame.saved_local;
                        ctx.local_size_scale = frame.saved_local_sz;
                        ctx.sync_env_from_engine();
                        if let Some(s) = ctx.strict.as_deref_mut() {
                            let _ = s.align_stack.pop();
                            s.current_size_scale = frame.parent_size_scale;
                            s.operator_letters = frame.parent_op_letters;
                            s.is_inner = frame.parent_is_inner;
                            s.tag_scope.eqn_nest_start = frame.parent_eqn_flags.0;
                            s.tag_scope.eqn_nestable_parent = frame.parent_eqn_flags.1;
                            s.tag_scope.eqn_at_root_start = frame.parent_eqn_flags.2;
                        }
                        mode = frame.parent_mode;
                        infix = frame.parent_infix;
                        items = frame.parent_items;

                        let end_rel = rel_start.saturating_add(src_len);
                        let span_len = end_rel
                            .saturating_sub(frame.group_rel_start)
                            .max(frame.group_src_len);
                        for sub_it in &mut sub_items {
                            let rel_in_grp =
                                sub_it.rel_src_start.saturating_sub(frame.group_rel_start);
                            let clamped_rel = rel_in_grp.min(span_len);
                            let clamped_len =
                                sub_it.src_len.min(span_len.saturating_sub(clamped_rel));
                            *sub_it = rebase_item_span(sub_it.clone(), clamped_rel, clamped_len);
                        }
                        if !frame.in_text && sub_items.is_empty() {
                            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                            let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
                            sub_items.push(SemanticItem {
                                rel_src_start: span_len / 2,
                                src_len: 0,
                                node: ph,
                            });
                        }
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let group_node = Arc::new(SemanticNode::new(
                            span_len,
                            SemanticKind::Row {
                                items: sub_items.into(),
                                is_brace_scope: true,
                                edit_zone: false,
                            },
                        ));
                        let base_item = SemanticItem {
                            rel_src_start: frame.group_rel_start,
                            src_len: span_len,
                            node: group_node,
                        };
                        if frame.in_text {
                            items.push(base_item);
                        } else {
                            let scripted =
                                attach_trailing_scripts(base_item, stream, mode, ctx).await;
                            items.push(scripted);
                        }
                        continue;
                    }
                } else {
                    let is_cmd_group_open = tok.kind() == TokenKind::ControlWord && {
                        let (cs, frozen) = split_control_word_name(tok.as_str());
                        cs == "begingroup" && (frozen || ctx.probe_macro("begingroup").is_none())
                    };
                    if tok.kind() == TokenKind::OpenBrace || is_cmd_group_open {
                        // Expanded `{ ... }` or `\begingroup ... \endgroup` from a macro body!
                        // Lower iteratively on `group_stack` using zero C call-stack frames.
                        let (sub_stream, span_len) = if is_cmd_group_open {
                            collect_expanded_cmd_substream(
                                stream,
                                rel_start,
                                src_len,
                                item_abs_end,
                                ctx.scope_abs_base,
                            )
                        } else {
                            (
                                collect_expanded_brace_substream(
                                    stream,
                                    src_len,
                                    item_abs_end,
                                    ctx.scope_abs_base,
                                ),
                                src_len,
                            )
                        };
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
                        let outer_stream = std::mem::replace(stream, sub_stream);
                        ctx.depth += 1;
                        ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
                        group_stack.push(ExpandedGroupFrame {
                            user_env_name: None,
                            outer_stream: Some(outer_stream),
                            parent_items: std::mem::take(&mut items),
                            parent_infix: infix.take(),
                            parent_mode: mode,
                            parent_size_scale: 1.0,
                            parent_op_letters: false,
                            parent_is_inner: false,
                            parent_eqn_flags: (false, false, false),
                            saved_env: ctx.env.clone(),
                            saved_local: ctx.local_delta.clone(),
                            saved_global: std::mem::take(&mut ctx.global_delta),
                            saved_local_sz: ctx.local_size_scale,
                            group_rel_start: rel_start,
                            group_src_len: span_len,
                            in_text: mode.in_text,
                        });
                        continue;
                    }
                }

                if mode.in_text {
                    lower_text_token(
                        tok,
                        rel_start,
                        src_len,
                        item_abs_start,
                        item_abs_end,
                        is_expanded,
                        stream,
                        &mut mode,
                        ctx,
                        &mut items,
                    )
                    .await;
                    continue;
                }

                // Active character check (`configmacros`) in strict math mode!
                if ctx.is_strict()
                    && !matches!(
                        tok.kind(),
                        TokenKind::ControlWord
                            | TokenKind::ControlChar
                            | TokenKind::Comment
                            | TokenKind::VerbSpan
                    )
                    && tok.as_str().chars().count() == 1
                    && let Some(ch) = tok.as_str().chars().next()
                    && let Some(active_mac) = ctx
                        .engine
                        .as_ref()
                        .and_then(|e| e.lookup_active_char(ch).cloned())
                {
                    if !ctx.check_max_macros(true, item_abs_end as usize) {
                        break;
                    }
                    ctx.budget.expansions += 1;
                    if let Some((expanded_toks, total_end)) = expand_macro_invocation_named(
                        &active_mac,
                        &ch.to_string(),
                        stream,
                        rel_start,
                        src_len,
                        ctx,
                    ) {
                        let call_len = total_end.saturating_sub(rel_start);
                        let exp_bytes: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
                        let rem_bytes = stream.remaining_byte_len();
                        let err_off = stream.err_offset(ctx);
                        if !ctx.check_buffer_len(exp_bytes.saturating_add(rem_bytes), err_off) {
                            break;
                        }
                        stream.push_expanded_tokens_with_origin(
                            &expanded_toks,
                            rel_start,
                            call_len,
                            item_abs_start,
                            stream.last_abs_end,
                        );
                    }
                    continue;
                }

                match tok.kind() {
                    TokenKind::Whitespace | TokenKind::Comment | TokenKind::OpenBrace => continue,

                    TokenKind::CloseBrace => {
                        ctx.strict_err_at(
                            "ExtraCloseMissingOpen",
                            "Extra close brace or missing open brace",
                            item_abs_end as usize,
                        );
                    }
                    TokenKind::SuperMark | TokenKind::SubMark => {
                        // Script with no preceding base (`^2` or `{}_1`): attach to empty placeholder base!
                        stream.push_front(StreamItem::Expanded {
                            tok,
                            rel_start,
                            src_len,
                            origin_start: item_abs_start,
                            origin_end: item_abs_end,
                        });
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let empty_base = SemanticItem {
                            rel_src_start: rel_start,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                        };
                        let scripted = attach_trailing_scripts(empty_base, stream, mode, ctx).await;
                        items.push(scripted);
                    }
                    TokenKind::PrimeMark => {
                        // Standalone prime without preceding atom: attach to empty base.
                        stream.push_front(StreamItem::Expanded {
                            tok,
                            rel_start,
                            src_len,
                            origin_start: item_abs_start,
                            origin_end: item_abs_end,
                        });
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        let empty_base = SemanticItem {
                            rel_src_start: rel_start,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(0, SemanticKind::Placeholder)),
                        };
                        let scripted = attach_trailing_scripts(empty_base, stream, mode, ctx).await;
                        items.push(scripted);
                    }
                    TokenKind::TildeSpace => {
                        // Plain TeX's `~`: `\penalty\@M\ ` (`Penalty(10_000)` before `0.25em` kern).
                        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                        items.push(SemanticItem {
                            rel_src_start: rel_start,
                            src_len: 0,
                            node: Arc::new(SemanticNode::new(0, SemanticKind::Penalty(10_000))),
                        });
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
                        if group_stack.is_empty() && stop == StopCond::TableCell {
                            stop_reason = StopReason::CellSep {
                                abs_end: item_abs_end,
                            };
                            break;
                        }
                        if ctx.is_strict() {
                            ctx.strict_err_at("Misplaced", "Misplaced &", item_abs_end as usize);
                        } else {
                            ctx.issue(
                                "misplaced-align",
                                "misplaced '&' outside table",
                                rel_start,
                                src_len,
                            );
                        }
                    }
                    TokenKind::DollarMark => {
                        if ctx.is_strict() {
                            // In MathJax's math parser, `$` is an ordinary character token.
                            let s_str = tok.as_str();
                            let count = s_str.len() as u32;
                            for idx in 0..count {
                                let c_rel = rel_start.saturating_add(idx);
                                let c_len = if src_len >= count { 1 } else { 0 };
                                let sym_item = make_math_char_item('$', c_rel, c_len, mode, ctx);
                                let scripted = if idx + 1 == count {
                                    attach_trailing_scripts(sym_item, stream, mode, ctx).await
                                } else {
                                    sym_item
                                };
                                items.push(scripted);
                            }
                        }
                    }
                    TokenKind::VerbSpan => {
                        if ctx.is_strict() {
                            handle_strict_verb_span(
                                tok.as_str(),
                                rel_start,
                                src_len,
                                item_abs_start,
                                item_abs_end,
                                is_expanded,
                                stream,
                                ctx,
                                &mut items,
                            );
                            continue;
                        }
                        let verb_item =
                            build_verb_text_run(tok.as_str(), rel_start, src_len, is_expanded, ctx);
                        items.push(verb_item);
                    }
                    TokenKind::HashMark => {
                        if ctx.is_strict() {
                            ctx.strict_err_at(
                                "CantUseHash1",
                                "You can't use 'macro parameter character #' in math mode",
                                item_abs_end as usize,
                            );
                        } else {
                            let sym_item = make_math_char_item('#', rel_start, src_len, mode, ctx);
                            let scripted =
                                attach_trailing_scripts(sym_item, stream, mode, ctx).await;
                            items.push(scripted);
                        }
                    }
                    TokenKind::OpenBracket | TokenKind::CloseBracket | TokenKind::CharTok => {
                        let ch = tok.as_str().chars().next().unwrap_or('?');
                        // Non-breaking space U+00A0 is ignored in math mode (`SPECIAL["\u{a0}"] = space`).
                        if ch == '\u{00A0}' {
                            continue;
                        }
                        // `amscd`: `@` followed by `[><VA.|=]` outside `CD` is misplaced (`AmsCdMethods.arrow`).
                        if ch == '@'
                            && ctx.is_strict()
                            && ctx
                                .engine
                                .as_ref()
                                .is_some_and(|e| e.is_pkg_active("amscd"))
                        {
                            stream.skip_ws_and_comments();
                            if stream
                                .peek()
                                .and_then(StreamItem::as_token)
                                .and_then(|t| t.as_str().chars().next())
                                .is_some_and(|nc| {
                                    matches!(nc, '>' | '<' | 'V' | 'A' | '.' | '|' | '=')
                                })
                            {
                                let next_it = stream.next().unwrap();
                                let err_off = next_it.abs_end(ctx.scope_abs_base) as usize;
                                ctx.strict_err_at("Misplaced", "Misplaced @", err_off);
                                break;
                            }
                        }
                        // `mathtools` `centercolon` option: `:` -> `\mathrel{\mathop\ordinarycolon}`!
                        if ch == ':' && ctx.engine.as_ref().is_some_and(|e| e.centercolon()) {
                            let sym_item = make_centered_colon_item(rel_start, src_len, ctx);
                            let scripted =
                                attach_trailing_scripts(sym_item, stream, mode, ctx).await;
                            items.push(scripted);
                            continue;
                        }
                        // Inside `\operatorname{...}`, `-` and `*` are `Ord` letters (`operatorLetters`).
                        let sym_item = if matches!(ch, '-' | '*')
                            && ctx.strict.as_ref().is_some_and(|s| s.operator_letters)
                        {
                            make_symbol_item(
                                ch,
                                SemAtomClass::Ord,
                                SymKind::Fixed,
                                rel_start,
                                src_len,
                                mode,
                                ctx,
                            )
                        } else {
                            make_math_char_item(ch, rel_start, src_len, mode, ctx)
                        };
                        let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx).await;
                        items.push(scripted);
                    }
                    TokenKind::ControlChar => {
                        let (raw_suffix, is_frozen_builtin, alias) =
                            split_control_word_with_alias(tok.as_str());
                        if let Some(a) = alias
                            && !a.is_empty()
                            && let Some(s) = ctx.strict.as_deref_mut()
                        {
                            s.let_alias = Some(a.to_owned());
                        }
                        let suffix = normalize_control_char_name(raw_suffix);
                        if group_stack.is_empty()
                            && stop == StopCond::TableCell
                            && suffix == "\\"
                            && (is_frozen_builtin || ctx.probe_macro("\\").is_none())
                        {
                            let cs_disp = match alias.filter(|a| !a.is_empty()) {
                                Some(a) => format!("\\{a}"),
                                None => "\\\\".to_owned(),
                            };
                            if let Some(s) = ctx.strict.as_deref_mut() {
                                s.let_alias = None;
                            }
                            let mut end_rel = rel_start.saturating_add(src_len);
                            let mut abs_end = item_abs_end;
                            if stream
                                .peek()
                                .and_then(StreamItem::as_token)
                                .is_some_and(|t| {
                                    t.kind() == TokenKind::CharTok && t.as_str() == "*"
                                })
                                && let Some(st) = stream.next()
                            {
                                end_rel = st.rel_start().saturating_add(st.src_len());
                                abs_end = stream.last_abs_end;
                            }
                            let mut extra_space = None;
                            if stream
                                .peek()
                                .and_then(StreamItem::as_token)
                                .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
                            {
                                if let Some((dim_raw, _brk_end)) =
                                    read_optional_bracket_checked(stream, end_rel, ctx)
                                {
                                    abs_end = stream.last_abs_end;
                                    let trimmed = dim_raw.trim();
                                    if !trimmed.is_empty() {
                                        match parse_tex_dimen(trimmed) {
                                            Some(d) => extra_space = Some(d),
                                            None => {
                                                ctx.strict_err_at(
                                                    "BracketMustBeDimension",
                                                    format!("Bracket argument to {cs_disp} must be a dimension"),
                                                    stream.err_offset(ctx),
                                                );
                                                break;
                                            }
                                        }
                                    }
                                } else if ctx.has_strict_err() {
                                    break;
                                }
                            }
                            stop_reason = StopReason::RowBreak {
                                extra_space,
                                abs_end,
                            };
                            break;
                        }
                        lower_control_char_token(
                            suffix,
                            is_frozen_builtin,
                            rel_start,
                            src_len,
                            item_abs_start,
                            item_abs_end,
                            stream,
                            mode,
                            ctx,
                            &mut items,
                        )
                        .await;
                    }
                    TokenKind::ControlWord => {
                        let (name, is_frozen_builtin, alias) =
                            split_control_word_with_alias(tok.as_str());
                        if let Some(a) = alias
                            && !a.is_empty()
                            && let Some(s) = ctx.strict.as_deref_mut()
                        {
                            s.let_alias = Some(a.to_owned());
                        }
                        if name.is_empty() {
                            if ctx.is_strict() {
                                // Solitary trailing `\` at EOF resolves as control-space `" "` in MathJax!
                                lower_control_char_token(
                                    " ",
                                    false,
                                    rel_start,
                                    src_len,
                                    item_abs_start,
                                    item_abs_end,
                                    stream,
                                    mode,
                                    ctx,
                                    &mut items,
                                )
                                .await;
                                continue;
                            }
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
                        if active_stop == StopCond::TableCell
                            && matches!(
                                name,
                                "cr" | "newline"
                                    | "hline"
                                    | "hdashline"
                                    | "intertext"
                                    | "shortintertext"
                            )
                            && (is_frozen_builtin || ctx.probe_macro(name).is_none())
                        {
                            let cs_disp = match alias.filter(|a| !a.is_empty()) {
                                Some(a) => format!("\\{a}"),
                                None => format!("\\{name}"),
                            };
                            let mut resolved_ok = true;
                            if ctx.is_strict() && !is_frozen_builtin {
                                let err_off = item_abs_end as usize;
                                match ctx
                                    .engine
                                    .as_deref_mut()
                                    .map(|e| e.resolve_math_cmd(name, err_off))
                                {
                                    Some(Ok(pkg_catalog::CmdLookup::Undefined)) => {
                                        if let Some(s) = ctx.strict.as_deref_mut() {
                                            s.let_alias = None;
                                        }
                                        if let Some(nd) =
                                            try_render_noundefined(name, rel_start, src_len, ctx)
                                        {
                                            items.push(nd);
                                        } else {
                                            ctx.strict_err_at(
                                                "UndefinedControlSequence",
                                                format!("Undefined control sequence {cs_disp}"),
                                                err_off,
                                            );
                                        }
                                        resolved_ok = false;
                                    }
                                    Some(Err(e)) => {
                                        if let Some(s) = ctx.strict.as_deref_mut() {
                                            s.let_alias = None;
                                        }
                                        ctx.record_strict_error(e);
                                        resolved_ok = false;
                                    }
                                    _ => {}
                                }
                            }
                            if !resolved_ok {
                                continue;
                            }
                            match name {
                                "cr" | "newline" => {
                                    if let Some(s) = ctx.strict.as_deref_mut() {
                                        s.let_alias = None;
                                    }
                                    stop_reason = StopReason::RowBreak {
                                        extra_space: None,
                                        abs_end: item_abs_end,
                                    };
                                    break;
                                }
                                "hline" | "hdashline" if items.is_empty() => {
                                    if let Some(s) = ctx.strict.as_deref_mut() {
                                        s.let_alias = None;
                                    }
                                    stop_reason = StopReason::HLine {
                                        kind: if name == "hdashline" {
                                            crate::semantic::StrokeKind::Dashed
                                        } else {
                                            crate::semantic::StrokeKind::Solid
                                        },
                                        abs_end: item_abs_end,
                                    };
                                    break;
                                }
                                "intertext" | "shortintertext" => {
                                    if let Some(s) = ctx.strict.as_deref_mut() {
                                        s.let_alias = None;
                                    }
                                    let fallback = item_start.saturating_add(item_len);
                                    let Some((txt, _end_rel)) =
                                        read_raw_arg_text_checked(stream, fallback, &cs_disp, ctx)
                                    else {
                                        break;
                                    };
                                    stop_reason = StopReason::Intertext {
                                        text: txt,
                                        abs_end: stream.last_abs_end,
                                        cs_display: cs_disp,
                                    };
                                    break;
                                }
                                _ => {}
                            }
                        }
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
                        if active_stop == StopCond::RightDelim
                            && matches!(name, "right" | "middle")
                            && (is_frozen_builtin || ctx.probe_macro(name).is_none())
                        {
                            let cs_disp = match alias.filter(|a| !a.is_empty()) {
                                Some(a) => format!("\\{a}"),
                                None => format!("\\{name}"),
                            };
                            if let Some(s) = ctx.strict.as_deref_mut() {
                                s.let_alias = None;
                            }
                            if ctx.is_strict() && !is_frozen_builtin {
                                let err_off = item_abs_end as usize;
                                let resolved_ok = match ctx
                                    .engine
                                    .as_deref_mut()
                                    .map(|e| e.resolve_math_cmd(name, err_off))
                                {
                                    Some(Ok(pkg_catalog::CmdLookup::Undefined)) => {
                                        if let Some(nd) =
                                            try_render_noundefined(name, rel_start, src_len, ctx)
                                        {
                                            items.push(nd);
                                        } else {
                                            ctx.strict_err_at(
                                                "UndefinedControlSequence",
                                                format!("Undefined control sequence {cs_disp}"),
                                                err_off,
                                            );
                                        }
                                        false
                                    }
                                    Some(Err(e)) => {
                                        ctx.record_strict_error(e);
                                        false
                                    }
                                    _ => true,
                                };
                                if !resolved_ok {
                                    continue;
                                }
                            }
                            let fallback = item_start.saturating_add(item_len);
                            let (delim, end_rel) = if ctx.is_strict() {
                                let Some(res) = read_strict_delimiter_token(
                                    &cs_disp, false, stream, ctx, fallback,
                                ) else {
                                    break;
                                };
                                res
                            } else {
                                read_delimiter_token(stream, ctx, fallback)
                            };
                            if name == "right" {
                                stop_reason = StopReason::RightDelim {
                                    delim,
                                    rel_start: item_start,
                                    end_rel,
                                };
                            } else {
                                if ctx.is_strict() {
                                    // MathJax `\middle` closes the current sub-item and opens a fresh one.
                                    mode = initial_mode;
                                }
                                stop_reason = StopReason::MiddleDelim {
                                    delim,
                                    rel_start: item_start,
                                    src_len: end_rel.saturating_sub(item_start),
                                };
                            }
                            break;
                        }

                        // 1. Probe `MacroEnv` unless frozen by `\let` (records BOTH positive AND negative probes in `MacroReadSet`, INV-3)!
                        if !is_frozen_builtin
                            && !is_macro_def_command(name)
                            && let Some(mac) = ctx.probe_macro(name)
                        {
                            if !ctx.check_max_macros(true, item_abs_end as usize) {
                                break;
                            }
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
                            let cs_label = format!("\\{name}");
                            let Some((expanded_toks, total_end)) = expand_macro_invocation_named(
                                &mac, &cs_label, stream, rel_start, src_len, ctx,
                            ) else {
                                if ctx.has_strict_err() {
                                    break;
                                }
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
                            let exp_bytes: usize =
                                expanded_toks.iter().map(|t| t.as_str().len()).sum();
                            let rem_bytes = stream.remaining_byte_len();
                            let err_off = stream.err_offset(ctx);
                            if !ctx.check_buffer_len(exp_bytes.saturating_add(rem_bytes), err_off) {
                                break;
                            }
                            stream.push_expanded_tokens_with_origin(
                                &expanded_toks,
                                rel_start,
                                call_len,
                                item_abs_start,
                                stream.last_abs_end,
                            );
                            continue;
                        }

                        // 1b. Expanded / streamed `\begin` or `\end`!
                        if name == "begin" {
                            let outer_lvl = group_stack.is_empty();
                            lower_streamed_begin_env(
                                rel_start,
                                src_len,
                                item_abs_start,
                                stream,
                                &mut mode,
                                ctx,
                                &mut group_stack,
                                &mut items,
                                &mut infix,
                                outer_lvl,
                            )
                            .await;
                            continue;
                        }
                        if matches!(name, "end" | "@enduserenv") && ctx.is_strict() {
                            handle_strict_end_env(
                                name == "@enduserenv",
                                stream,
                                &mut mode,
                                ctx,
                                &mut group_stack,
                                &mut apart_stack,
                                &mut items,
                                &mut infix,
                            )
                            .await;
                            continue;
                        }

                        // 2. Check infix fraction commands (`\over`, `\atop`, `\choose`, `\brace`, `\brack`, `\above`, `*withdelims`).
                        if let Some(pending) =
                            try_parse_infix_fraction(name, rel_start, src_len, stream, ctx)
                        {
                            if infix.is_some() {
                                if ctx.is_strict() {
                                    ctx.strict_err_at(
                                        "AmbiguousUseOf",
                                        format!("Ambiguous use of \\{name}"),
                                        stream.err_offset(ctx),
                                    );
                                } else {
                                    ctx.issue(
                                        "ambiguous-infix",
                                        format!(
                                            "multiple infix fraction operators (\\{name}) in one group"
                                        ),
                                        rel_start,
                                        src_len,
                                    );
                                }
                            } else {
                                let num_items = std::mem::take(&mut items);
                                infix = Some((num_items, pending));
                            }
                            continue;
                        }

                        // 2b. Scoped font declarations (`\rm`, `\bf`, `\it`, `\cal`, `\sf`, `\tt`, ...)
                        // apply to the remainder of the current group rather than taking a single argument!
                        if let Some(decl_font) = match_font_declaration(name) {
                            if let Some(s) = ctx.strict.as_deref_mut() {
                                s.let_alias = None;
                            }
                            if ctx.is_strict() && !is_frozen_builtin {
                                let err_off = item_abs_end as usize;
                                if let Some(eng) = ctx.engine.as_deref_mut() {
                                    match eng.resolve_math_cmd(name, err_off) {
                                        Ok(pkg_catalog::CmdLookup::Undefined) => {
                                            if let Some(item) = try_render_noundefined(
                                                name, rel_start, src_len, ctx,
                                            ) {
                                                items.push(item);
                                            } else {
                                                ctx.strict_err_at(
                                                    "UndefinedControlSequence",
                                                    format!("Undefined control sequence \\{name}"),
                                                    err_off,
                                                );
                                            }
                                            continue;
                                        }
                                        Err(e) => {
                                            ctx.record_strict_error(e);
                                            continue;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            mode.font = decl_font;
                            continue;
                        }

                        // 3. Dispatch built-in TeX / MathJax / `amsmath` control sequence!
                        let prev_cell_top = std::mem::replace(
                            &mut ctx.at_table_cell_top,
                            active_stop == StopCond::TableCell,
                        );
                        let dispatched = dispatch_math_command(
                            name,
                            is_frozen_builtin,
                            rel_start,
                            src_len,
                            item_abs_start,
                            item_abs_end,
                            stream,
                            &mut mode,
                            ctx,
                            &mut items,
                        )
                        .await;
                        ctx.at_table_cell_top = prev_cell_top;
                        if let Some(built_item) = dispatched {
                            let can_script = !matches!(
                                built_item.node.kind,
                                SemanticKind::StyleChange { .. }
                                    | SemanticKind::Kern(_)
                                    | SemanticKind::Penalty(_)
                            ) && !ctx
                                .strict
                                .as_ref()
                                .is_some_and(|s| s.tag_scope.produced_equation_node);
                            let final_item = if can_script {
                                attach_trailing_scripts(built_item, stream, mode, ctx).await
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

fn report_unclosed_user_env_at_boundary(
    uenv_name: &str,
    stream: &TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
) {
    let boundary = ctx
        .strict
        .as_ref()
        .map(|s| s.enclosing_boundary.clone())
        .unwrap_or_default();
    match boundary {
        EnclosingBoundary::Stop => {
            let off = ctx
                .strict
                .as_ref()
                .map_or(stream.last_abs_end as usize, |s| {
                    s.fallback_err_offset.unwrap_or(s.source_len)
                });
            ctx.strict_err_at(
                "EnvMissingEnd",
                format!("Missing \\end{{{uenv_name}}}"),
                off,
            );
        }
        EnclosingBoundary::CloseBrace { end_off } => {
            ctx.strict_err_at(
                "ExtraCloseMissingOpen",
                "Extra close brace or missing open brace",
                end_off as usize,
            );
        }
        EnclosingBoundary::EndEnv { name, end_off } => {
            ctx.strict_err_at(
                "EnvBadEnd",
                format!("\\begin{{{uenv_name}}} ended with \\end{{{name}}}"),
                end_off as usize,
            );
        }
    }
}

fn report_unclosed_brace_at_boundary(stream: &TokenStream, ctx: &mut LowerCtx<'_, '_>) {
    let boundary = ctx
        .strict
        .as_ref()
        .map(|s| s.enclosing_boundary.clone())
        .unwrap_or_default();
    match boundary {
        EnclosingBoundary::Stop => {
            let off = ctx
                .strict
                .as_ref()
                .map_or(stream.last_abs_end as usize, |s| {
                    s.fallback_err_offset.unwrap_or(s.source_len)
                });
            ctx.strict_err_at(
                "ExtraOpenMissingClose",
                "Extra open brace or missing close brace",
                off,
            );
        }
        EnclosingBoundary::CloseBrace { end_off } => {
            ctx.strict_err_at(
                "ExtraOpenMissingClose",
                "Extra open brace or missing close brace",
                end_off as usize,
            );
        }
        EnclosingBoundary::EndEnv { name, end_off } => {
            ctx.strict_err_at(
                "MissingBeginExtraEnd",
                format!("Missing \\begin{{{name}}} or extra \\end{{{name}}}"),
                end_off as usize,
            );
        }
    }
}

pub(super) fn report_unclosed_left_at_boundary(stream: &TokenStream, ctx: &mut LowerCtx<'_, '_>) {
    let boundary = ctx
        .strict
        .as_ref()
        .map(|s| s.enclosing_boundary.clone())
        .unwrap_or_default();
    match boundary {
        EnclosingBoundary::Stop => {
            let off = ctx
                .strict
                .as_ref()
                .map_or(stream.last_abs_end as usize, |s| {
                    s.fallback_err_offset.unwrap_or(s.source_len)
                });
            ctx.strict_err_at(
                "ExtraLeftMissingRight",
                "Extra \\left or missing \\right",
                off,
            );
        }
        EnclosingBoundary::CloseBrace { end_off } => {
            ctx.strict_err_at(
                "ExtraCloseMissingOpen",
                "Extra close brace or missing open brace",
                end_off as usize,
            );
        }
        EnclosingBoundary::EndEnv { name, end_off } => {
            ctx.strict_err_at(
                "MissingBeginExtraEnd",
                format!("Missing \\begin{{{name}}} or extra \\end{{{name}}}"),
                end_off as usize,
            );
        }
    }
}

pub(super) fn make_centered_colon_item(
    rel_start: u32,
    src_len: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> SemanticItem {
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let inner_op = Arc::new(SemanticNode::new(
        src_len,
        SemanticKind::OpAtom {
            large_ch: None,
            small_ch: Some(':'),
            label: None,
            body: None,
            limits: SemLimits::AutoDisp,
        },
    ));
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    SemanticItem {
        rel_src_start: rel_start,
        src_len,
        node: Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::ClassOverride {
                class: SemAtomClass::Rel,
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len,
                    node: inner_op,
                },
            },
        )),
    }
}

#[allow(clippy::too_many_arguments)]
async fn lower_control_char_token(
    suffix: &str,
    is_frozen_builtin: bool,
    rel_start: u32,
    src_len: u32,
    item_abs_start: u32,
    item_abs_end: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
) {
    if !is_frozen_builtin
        && !suffix.is_empty()
        && let Some(mac) = ctx.probe_macro(suffix)
    {
        if !ctx.check_max_macros(true, item_abs_end as usize) {
            return;
        }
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
            return;
        }
        ctx.budget.expansions += 1;
        let cs_label = format!("\\{suffix}");
        let Some((expanded_toks, total_end)) =
            expand_macro_invocation_named(&mac, &cs_label, stream, rel_start, src_len, ctx)
        else {
            if ctx.has_strict_err() {
                return;
            }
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
            return;
        };
        let call_len = total_end.saturating_sub(rel_start);
        let exp_bytes: usize = expanded_toks.iter().map(|t| t.as_str().len()).sum();
        let rem_bytes = stream.remaining_byte_len();
        let err_off = stream.err_offset(ctx);
        if !ctx.check_buffer_len(exp_bytes.saturating_add(rem_bytes), err_off) {
            return;
        }
        stream.push_expanded_tokens_with_origin(
            &expanded_toks,
            rel_start,
            call_len,
            item_abs_start,
            stream.last_abs_end,
        );
        return;
    }

    if ctx.is_strict() && !is_frozen_builtin {
        if let Some(eng) = ctx.engine.as_deref_mut() {
            match eng.resolve_math_cmd(suffix, item_abs_end as usize) {
                Ok(pkg_catalog::CmdLookup::Undefined) => {
                    if let Some(nd_item) = try_render_noundefined(suffix, rel_start, src_len, ctx) {
                        items.push(nd_item);
                    } else {
                        ctx.strict_err_at(
                            "UndefinedControlSequence",
                            format!("Undefined control sequence \\{suffix}"),
                            item_abs_end as usize,
                        );
                    }
                    return;
                }
                Err(e) => {
                    ctx.record_strict_error(e);
                    return;
                }
                _ => {}
            }
        }
    }

    // Delimiter alias via `\let\lp=(` on a control char if defined!
    if ctx.is_strict()
        && !matches!(
            suffix,
            " " | "\u{00A0}" | "\\" | "," | ":" | ">" | ";" | "!"
        )
        && let Some(delim_ch) = ctx
            .engine
            .as_ref()
            .and_then(|e| e.resolve_delim(&format!("\\{suffix}")))
        && delim_ch == '\0'
    {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        items.push(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Row {
                    items: Arc::from(&[][..]),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            )),
        });
        return;
    }

    if suffix == " " || suffix == "\u{00A0}" {
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        items.push(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Kern(SemDim::font_em(ONE_EM / 4)),
            )),
        });
    } else if suffix == "\\" {
        // Top-level `\\`: `CrLaTeX` outside an alignment (`Penalty(-10_000)`), consuming
        // immediately adjacent `*` and `[dimen]` if present!
        let mut end_rel = rel_start.saturating_add(src_len);
        if stream
            .peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| t.kind() == TokenKind::CharTok && t.as_str() == "*")
            && let Some(st) = stream.next()
        {
            end_rel = st.rel_start().saturating_add(st.src_len());
        }
        if stream
            .peek()
            .and_then(StreamItem::as_token)
            .is_some_and(|t| t.kind() == TokenKind::OpenBracket)
        {
            if let Some((dim_raw, brk_end)) = read_optional_bracket_text(stream, end_rel) {
                end_rel = brk_end;
                let trimmed = dim_raw.trim();
                if !trimmed.is_empty() && parse_tex_dimen(trimmed).is_none() && ctx.is_strict() {
                    ctx.strict_err_at(
                        "BracketMustBeDimension",
                        "Bracket argument to \\\\ must be a dimension",
                        stream.err_offset(ctx),
                    );
                    return;
                }
            } else if ctx.is_strict() {
                // Unclosed `[` on `\\[` in MathJax `get_brackets`: ignored (leaves `[` in stream? Wait: `get_brackets` returns `""` or errors on `}`!).
            }
        }
        let span_len = end_rel.saturating_sub(rel_start).max(src_len);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        items.push(SemanticItem {
            rel_src_start: rel_start,
            src_len: span_len,
            node: Arc::new(SemanticNode::new(span_len, SemanticKind::Penalty(-10_000))),
        });
    } else if suffix == "*" {
        let times_item = make_symbol_item(
            '\u{00D7}',
            SemAtomClass::Bin,
            SymKind::Fixed,
            0,
            src_len,
            mode,
            ctx,
        );
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        items.push(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Discretionary(times_item),
            )),
        });
    } else if let Some(sp) = space_command(suffix) {
        let dim = conv_ast_length(sp);
        ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
        items.push(SemanticItem {
            rel_src_start: rel_start,
            src_len,
            node: Arc::new(SemanticNode::new(src_len, SemanticKind::Kern(dim))),
        });
    } else if matches!(suffix, "'" | "`" | "^" | "\"" | "~" | "=" | "." | "\\") {
        // Control-char math/text accents or escaped commands handled via `dispatch_math_command` if registered!
        if let Some(built_item) = dispatch_math_command(
            suffix,
            is_frozen_builtin,
            rel_start,
            src_len,
            item_abs_start,
            item_abs_end,
            stream,
            &mut { mode },
            ctx,
            items,
        )
        .await
        {
            let scripted = attach_trailing_scripts(built_item, stream, mode, ctx).await;
            items.push(scripted);
        }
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
        let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx).await;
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
        let scripted = attach_trailing_scripts(sym_item, stream, mode, ctx).await;
        items.push(scripted);
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_strict_verb_span(
    raw: &str,
    rel_start: u32,
    src_len: u32,
    item_abs_start: u32,
    item_abs_end: u32,
    is_expanded: bool,
    stream: &mut TokenStream,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
) {
    // Check whether `\verb` is actually resolved to the builtin `verb` package!
    let verb_lookup = ctx
        .engine
        .as_deref_mut()
        .map(|e| e.resolve_math_cmd("verb", (item_abs_start + 5) as usize));
    match verb_lookup {
        Some(Ok(pkg_catalog::CmdLookup::Builtin("verb"))) => {}
        Some(Err(e)) => {
            ctx.record_strict_error(e);
            return;
        }
        _ => {
            // `"verb"` is either a user macro or undefined! Split `"\\verb"` + rest back onto `stream`.
            let rest = &raw[5..];
            if !rest.is_empty() {
                let rest_toks = crate::cst::lex_tokens(rest);
                if is_expanded {
                    stream.push_expanded_tokens_with_origin(
                        &rest_toks,
                        rel_start + 5,
                        src_len.saturating_sub(5),
                        item_abs_start,
                        item_abs_end,
                    );
                } else {
                    let mut off = rel_start + 5;
                    let mut staged = Vec::with_capacity(rest_toks.len());
                    for rt in rest_toks {
                        let rlen = rt.text_len();
                        staged.push((rt, off, rlen));
                        off = off.saturating_add(rlen);
                    }
                    for (rt, r_off, r_len) in staged.into_iter().rev() {
                        stream.push_front(StreamItem::Cst {
                            elem: CstElement::Token(rt),
                            rel_start: r_off,
                            src_len: r_len,
                        });
                    }
                }
            }
            let verb_tok = CstToken::new(TokenKind::ControlWord, "\\verb");
            if is_expanded {
                stream.push_front(StreamItem::Expanded {
                    tok: verb_tok,
                    rel_start,
                    src_len: 5.min(src_len),
                    origin_start: item_abs_start,
                    origin_end: item_abs_start + 5.min(src_len),
                });
            } else {
                stream.push_front(StreamItem::Cst {
                    elem: CstElement::Token(verb_tok),
                    rel_start,
                    src_len: 5.min(src_len),
                });
            }
            return;
        }
    }

    // Check if closed on the same line or across subsequent stream tokens (multiline `\verb`).
    let mut rest = raw.strip_prefix("\\verb").unwrap_or("");
    if let Some(after_star) = rest.strip_prefix('*')
        && after_star
            .as_bytes()
            .first()
            .is_some_and(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    {
        rest = after_star;
    }
    let mut chars = rest.chars();
    let Some(delim) = chars.next() else {
        ctx.strict_err_at(
            "MissingArgFor",
            "Missing argument for \\verb",
            item_abs_end as usize,
        );
        return;
    };
    let body = chars.as_str();
    if !body.is_empty() && body.ends_with(delim) {
        let verb_item = build_verb_text_run(raw, rel_start, src_len, is_expanded, ctx);
        items.push(verb_item);
        return;
    }

    // Multiline `\verb`: scan remaining `stream` for closing `delim`!
    let mut full = String::from(raw);
    let mut end_rel = rel_start.saturating_add(src_len);
    let mut found = false;
    while let Some(next_it) = stream.next() {
        let text = match &next_it {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if let Some(pos) = text.find(delim) {
            let split_at = pos + delim.len_utf8();
            full.push_str(&text[..split_at]);
            let tail = &text[split_at..];
            let it_rel = next_it.rel_start();
            let it_len = next_it.src_len();
            if !tail.is_empty() {
                let tail_toks = crate::cst::lex_tokens(tail);
                stream.push_expanded_tokens_with_origin(
                    &tail_toks,
                    it_rel
                        .saturating_add(split_at as u32)
                        .min(it_rel.saturating_add(it_len)),
                    it_len.saturating_sub(split_at as u32),
                    next_it
                        .abs_start(ctx.scope_abs_base)
                        .saturating_add(split_at as u32),
                    next_it.abs_end(ctx.scope_abs_base),
                );
            }
            end_rel = it_rel.saturating_add((split_at as u32).min(it_len));
            found = true;
            break;
        }
        end_rel = next_it.rel_start().saturating_add(next_it.src_len());
        full.push_str(&text);
    }
    if !found {
        let off = ctx
            .strict
            .as_ref()
            .map_or(stream.last_abs_end as usize, |s| {
                s.fallback_err_offset.unwrap_or(s.source_len)
            });
        ctx.strict_err_at(
            "NoClosingDelim",
            "Can't find closing delimiter for \\verb",
            off,
        );
        return;
    }
    let total_span = end_rel.saturating_sub(rel_start).max(src_len);
    let verb_item = build_verb_text_run(&full, rel_start, total_span, true, ctx);
    items.push(verb_item);
}

#[allow(clippy::too_many_arguments)]
async fn lower_strict_cst_node(
    cst_sub: &Arc<CstNode>,
    rel_start: u32,
    src_len: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
    at_outer_group_level: bool,
) {
    match cst_sub.kind {
        NodeKind::BraceScope => {
            if ctx.depth >= MAX_NESTING {
                ctx.strict_err_at(
                    "MaxMacroSub1",
                    "MathJax maximum macro substitution count exceeded; is here a recursive macro call?",
                    (ctx.scope_abs_base + rel_start + src_len) as usize,
                );
                return;
            }
            let inner = if cst_sub.children.len() >= 2 {
                &cst_sub.children[1..cst_sub.children.len() - 1]
            } else {
                &[][..]
            };
            let close_abs_end = ctx
                .scope_abs_base
                .saturating_add(rel_start)
                .saturating_add(src_len);

            let (saved_size, saved_op, saved_inner, saved_nest_p, saved_nest_s, saved_bound) = ctx
                .strict
                .as_deref_mut()
                .map(|s| {
                    if !items.is_empty()
                        && let Some(al) = s.align_stack.last_mut()
                    {
                        al.cell_has_items = true;
                    }
                    s.align_stack.push(AlignmentCtx {
                        env_kind: "{".into(),
                        ..AlignmentCtx::default()
                    });
                    let prev_size = s.current_size_scale;
                    let prev_op = s.operator_letters;
                    let prev_inner = std::mem::replace(&mut s.is_inner, true);
                    let prev_np = std::mem::replace(&mut s.tag_scope.eqn_nestable_parent, false);
                    let prev_ns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, false);
                    let prev_b = std::mem::replace(
                        &mut s.enclosing_boundary,
                        EnclosingBoundary::CloseBrace {
                            end_off: close_abs_end,
                        },
                    );
                    (prev_size, prev_op, prev_inner, prev_np, prev_ns, prev_b)
                })
                .unwrap_or((1.0, false, false, false, false, EnclosingBoundary::Stop));

            let mut sub_stream_items = Vec::with_capacity(inner.len() + 2);
            flatten_cst_for_strict(inner, 1, &mut sub_stream_items);
            let mut sub_stream = TokenStream::from_items_with_end(
                sub_stream_items,
                ctx.scope_abs_base
                    .saturating_add(rel_start)
                    .saturating_add(1),
            );
            sub_stream.scope_abs_base = ctx.scope_abs_base.saturating_add(rel_start);
            let prev_abs_base = ctx.scope_abs_base;
            let saved_local = ctx.local_delta.clone();
            let saved_local_sz = ctx.local_size_scale;
            ctx.scope_abs_base = prev_abs_base.saturating_add(rel_start);

            let mut sub_items =
                lower_stream_until_scoped(&mut sub_stream, mode, ctx, StopCond::None, true)
                    .await
                    .0;

            ctx.scope_abs_base = prev_abs_base;
            ctx.local_delta = saved_local;
            ctx.local_size_scale = saved_local_sz;
            if let Some(s) = ctx.strict.as_deref_mut() {
                let _ = s.align_stack.pop();
                s.current_size_scale = saved_size;
                s.operator_letters = saved_op;
                s.is_inner = saved_inner;
                s.tag_scope.eqn_nestable_parent = saved_nest_p;
                s.tag_scope.eqn_nest_start = saved_nest_s;
                s.enclosing_boundary = saved_bound;
            }
            if ctx.has_strict_err() {
                return;
            }

            for sub_it in &mut sub_items {
                if sub_it.rel_src_start.saturating_add(sub_it.src_len) > src_len {
                    let c_start = sub_it.rel_src_start.min(src_len);
                    let c_len = sub_it.src_len.min(src_len.saturating_sub(c_start));
                    *sub_it = rebase_item_span(sub_it.clone(), c_start, c_len);
                }
            }
            if !mode.in_text && sub_items.is_empty() {
                ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
                let ph = Arc::new(SemanticNode::new(0, SemanticKind::Placeholder));
                sub_items.push(SemanticItem {
                    rel_src_start: src_len / 2,
                    src_len: 0,
                    node: ph,
                });
            }
            ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
            let node = Arc::new(SemanticNode::new(
                src_len,
                SemanticKind::Row {
                    items: sub_items.into(),
                    is_brace_scope: true,
                    edit_zone: false,
                },
            ));
            let base_item = SemanticItem {
                rel_src_start: rel_start,
                src_len,
                node,
            };
            if mode.in_text {
                items.push(base_item);
            } else {
                let scripted = attach_trailing_scripts(base_item, stream, mode, ctx).await;
                items.push(scripted);
            }
        }
        NodeKind::EnvScope => {
            if mode.in_text {
                if ctx.engine.as_ref().is_some_and(|e| e.textmacros_active()) {
                    let abs_after_begin = ctx
                        .scope_abs_base
                        .saturating_add(rel_start)
                        .saturating_add(6);
                    ctx.strict_err_at(
                        "MathModeOnly",
                        "\\begin is only supported in math mode",
                        abs_after_begin as usize,
                    );
                } else {
                    // Without `textmacros`, `\begin{...}...\end{...}` in `\text` is plain text!
                    let mut flat = Vec::new();
                    flatten_cst_all_tokens(&cst_sub.children, rel_start, &mut flat);
                    for f in flat.into_iter().rev() {
                        stream.push_front(f);
                    }
                }
                return;
            }

            let Some((env_name, hdr_bytes)) = env_grid::peek_env_scope_name(cst_sub) else {
                let mut flat = Vec::new();
                flatten_cst_all_tokens(&cst_sub.children, rel_start, &mut flat);
                for f in flat.into_iter().rev() {
                    stream.push_front(f);
                }
                return;
            };
            let hdr_abs_end = ctx
                .scope_abs_base
                .saturating_add(rel_start)
                .saturating_add(hdr_bytes) as usize;
            if env_name.contains('\\') {
                ctx.strict_err_at(
                    "InvalidEnv",
                    format!("Invalid environment name '{env_name}'"),
                    hdr_abs_end,
                );
                return;
            }
            if !ctx.check_max_macros(false, hdr_abs_end) {
                return;
            }
            let lookup = match ctx
                .engine
                .as_deref_mut()
                .map(|e| e.resolve_env(&env_name, hdr_abs_end))
            {
                Some(Ok(l)) => l,
                Some(Err(e)) => {
                    ctx.record_strict_error(e);
                    return;
                }
                None => pkg_catalog::EnvLookup::Builtin("base"),
            };
            match lookup {
                pkg_catalog::EnvLookup::Unknown => {
                    ctx.strict_err_at(
                        "UnknownEnv",
                        format!("Unknown environment '{env_name}'"),
                        hdr_abs_end,
                    );
                }
                pkg_catalog::EnvLookup::UserEnv(_) => {
                    // Flatten CST `EnvScope` back onto `stream` so `lower_streamed_begin_env`
                    // handles user environments uniformly (with optional `[default]` and `{arg}`s)!
                    let mut flat = Vec::new();
                    flatten_cst_env_to_stream(&cst_sub.children, rel_start, &mut flat);
                    for f in flat.into_iter().rev() {
                        stream.push_front(f);
                    }
                }
                pkg_catalog::EnvLookup::Builtin(owner_pkg) => {
                    let prev_abs_base = ctx.scope_abs_base;
                    ctx.scope_abs_base = prev_abs_base.saturating_add(rel_start);
                    let prev_root_start = ctx.strict.as_deref_mut().map(|s| {
                        let ok = s.tag_scope.eqn_at_root_start
                            && items.is_empty()
                            && at_outer_group_level;
                        std::mem::replace(&mut s.tag_scope.eqn_at_root_start, ok)
                    });
                    let env_node =
                        env_grid::lower_env_scope_strict(cst_sub, owner_pkg, mode, ctx).await;
                    ctx.scope_abs_base = prev_abs_base;
                    let is_eqn = ctx
                        .strict
                        .as_ref()
                        .is_some_and(|s| s.tag_scope.produced_equation_node);
                    if let (Some(prev), Some(s)) = (prev_root_start, ctx.strict.as_deref_mut()) {
                        s.tag_scope.eqn_at_root_start = prev && items.is_empty() && !is_eqn;
                    }
                    if ctx.has_strict_err() {
                        return;
                    }
                    let base_item = SemanticItem {
                        rel_src_start: rel_start,
                        src_len,
                        node: env_node,
                    };
                    let final_item = if is_eqn {
                        base_item
                    } else {
                        attach_trailing_scripts(base_item, stream, mode, ctx).await
                    };
                    items.push(final_item);
                }
            }
        }
        _ => {
            let mut flat = Vec::new();
            flatten_cst_for_strict(&cst_sub.children, rel_start, &mut flat);
            for f in flat.into_iter().rev() {
                stream.push_front(f);
            }
        }
    }
}

fn flatten_cst_all_tokens(elems: &[CstElement], base_rel: u32, out: &mut Vec<StreamItem>) {
    let mut stack: Vec<(&[CstElement], usize, u32)> = vec![(elems, 0, base_rel)];
    while let Some((slice, idx, cur)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let el = &slice[*idx];
        let start = *cur;
        let len = el.text_len();
        *cur = start.saturating_add(len);
        *idx += 1;
        match el {
            CstElement::Token(_) => out.push(StreamItem::Cst {
                elem: el.clone(),
                rel_start: start,
                src_len: len,
            }),
            CstElement::Node(n) => stack.push((&n.children, 0, start)),
        }
    }
}

/// Flattens a CST `EnvScope` (including `EnvRow` and `EnvCell` wrappers) back into top-level
/// `StreamItem`s while preserving nested `BraceScope` and inner `EnvScope` nodes!
fn flatten_cst_env_to_stream(elems: &[CstElement], base_rel: u32, out: &mut Vec<StreamItem>) {
    let mut stack: Vec<(&[CstElement], usize, u32)> = vec![(elems, 0, base_rel)];
    while let Some((slice, idx, cur)) = stack.last_mut() {
        if *idx >= slice.len() {
            stack.pop();
            continue;
        }
        let el = &slice[*idx];
        let start = *cur;
        let len = el.text_len();
        *cur = start.saturating_add(len);
        *idx += 1;
        match el {
            CstElement::Node(n)
                if matches!(
                    n.kind,
                    NodeKind::EnvRow
                        | NodeKind::EnvCell
                        | NodeKind::CmdScope
                        | NodeKind::MalformedScope
                ) =>
            {
                stack.push((&n.children, 0, start));
            }
            _ => out.push(StreamItem::Cst {
                elem: el.clone(),
                rel_start: start,
                src_len: len,
            }),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn lower_streamed_begin_env(
    begin_rel_start: u32,
    begin_src_len: u32,
    begin_abs_start: u32,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    group_stack: &mut Vec<ExpandedGroupFrame>,
    items: &mut Vec<SemanticItem>,
    infix: &mut Option<(Vec<SemanticItem>, PendingInfix)>,
    at_outer_group_level: bool,
) {
    let Some((env_raw, name_end_rel)) =
        read_raw_arg_text(stream, begin_rel_start.saturating_add(begin_src_len))
    else {
        if ctx.is_strict() {
            ctx.strict_err_at(
                "MissingArgFor",
                "Missing argument for \\begin",
                stream.err_offset(ctx),
            );
        } else {
            ctx.issue(
                "missing-arg",
                "missing environment name after \\begin",
                begin_rel_start,
                begin_src_len,
            );
        }
        return;
    };
    let env_name = env_raw.trim().to_owned();
    let hdr_err_off = stream.err_offset(ctx);
    if ctx.is_strict() && (env_name.contains('\\') || env_name.is_empty()) {
        if env_name.contains('\\') {
            ctx.strict_err_at(
                "InvalidEnv",
                format!("Invalid environment name '{env_name}'"),
                hdr_err_off,
            );
        } else {
            ctx.strict_err_at(
                "UnknownEnv",
                format!("Unknown environment '{env_name}'"),
                hdr_err_off,
            );
        }
        return;
    }
    if !ctx.check_max_macros(false, hdr_err_off) {
        return;
    }

    if ctx.is_strict() {
        let lookup = match ctx
            .engine
            .as_deref_mut()
            .map(|e| e.resolve_env(&env_name, hdr_err_off))
        {
            Some(Ok(l)) => l,
            Some(Err(e)) => {
                ctx.record_strict_error(e);
                return;
            }
            None => pkg_catalog::EnvLookup::Builtin("base"),
        };
        match lookup {
            pkg_catalog::EnvLookup::Unknown => {
                ctx.strict_err_at(
                    "UnknownEnv",
                    format!("Unknown environment '{env_name}'"),
                    hdr_err_off,
                );
            }
            pkg_catalog::EnvLookup::UserEnv(uenv) => {
                lower_strict_user_env_call(
                    &env_name,
                    &uenv,
                    begin_rel_start,
                    name_end_rel,
                    begin_abs_start,
                    stream,
                    *mode,
                    ctx,
                    group_stack,
                    items,
                    infix,
                );
            }
            pkg_catalog::EnvLookup::Builtin(owner_pkg) => {
                lower_strict_expanded_builtin_env(
                    &env_name,
                    owner_pkg,
                    begin_rel_start,
                    name_end_rel,
                    stream,
                    *mode,
                    ctx,
                    items,
                    at_outer_group_level,
                )
                .await;
            }
        }
        return;
    }

    // Incremental `Session` mode: check `probe_env` or collect tokens to `\end{env_name}`!
    if let Some(uenv) = ctx.probe_env(&env_name) {
        lower_session_expanded_user_env(
            &env_name,
            &uenv,
            begin_rel_start,
            name_end_rel,
            stream,
            *mode,
            ctx,
            items,
        )
        .await;
    } else if let Some((body_str, total_end_rel)) =
        collect_stream_until_matching_end(&env_name, stream, name_end_rel, ctx)
    {
        let full_src = format!("\\begin{{{env_name}}}{body_str}\\end{{{env_name}}}");
        let (parsed, _) = crate::cst::parse_cst(&full_src);
        if let Some(env_cst) = parsed.children.first().and_then(CstElement::as_node)
            && env_cst.kind == NodeKind::EnvScope
        {
            let lowered = lower_env_scope_node(env_cst, *mode, ctx).await;
            let span_len = total_end_rel
                .saturating_sub(begin_rel_start)
                .max(begin_src_len);
            let remapped = remap_synthetic_node(&lowered, span_len);
            let base_item = SemanticItem {
                rel_src_start: begin_rel_start,
                src_len: span_len,
                node: remapped,
            };
            let scripted = attach_trailing_scripts(base_item, stream, *mode, ctx).await;
            items.push(scripted);
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn handle_strict_end_env(
    already_closed: bool,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    group_stack: &mut Vec<ExpandedGroupFrame>,
    apart_stack: &mut Vec<SavedApartClose>,
    items: &mut Vec<SemanticItem>,
    infix: &mut Option<(Vec<SemanticItem>, PendingInfix)>,
) {
    let cur_end = stream.last_abs_end;
    let end_abs_start = cur_end;
    let Some((env_raw, end_rel)) = read_raw_arg_text(stream, cur_end) else {
        ctx.strict_err_at(
            "MissingArgFor",
            "Missing argument for \\end",
            stream.err_offset(ctx),
        );
        return;
    };
    let env_name = env_raw.trim().to_owned();
    let end_abs_end = stream.last_abs_end;
    let err_off = stream.err_offset(ctx);
    if env_name.contains('\\') {
        ctx.strict_err_at(
            "InvalidEnv",
            format!("Invalid environment name '{env_name}'"),
            err_off,
        );
        return;
    }

    if already_closed {
        finish_strict_end_env(
            &env_name,
            end_rel,
            end_abs_end,
            stream,
            mode,
            ctx,
            group_stack,
            items,
            infix,
        )
        .await;
        return;
    }

    let lookup = match ctx
        .engine
        .as_deref_mut()
        .map(|e| e.resolve_env(&env_name, err_off))
    {
        Some(Ok(l)) => l,
        Some(Err(e)) => {
            ctx.record_strict_error(e);
            return;
        }
        None => pkg_catalog::EnvLookup::Builtin("base"),
    };

    match lookup {
        pkg_catalog::EnvLookup::Unknown => {
            if !ctx.check_max_macros(false, err_off) {
                return;
            }
            ctx.strict_err_at(
                "UnknownEnv",
                format!("Unknown environment '{env_name}'"),
                err_off,
            );
        }
        pkg_catalog::EnvLookup::Builtin(_) => {
            finish_strict_end_env(
                &env_name,
                end_rel,
                end_abs_end,
                stream,
                mode,
                ctx,
                group_stack,
                items,
                infix,
            )
            .await;
        }
        pkg_catalog::EnvLookup::UserEnv(uenv) => {
            if !ctx.check_max_macros(false, err_off) {
                return;
            }
            let has_open = ctx
                .strict
                .as_ref()
                .is_some_and(|s| s.user_env_open_count > 0);
            if has_open {
                if let Some(s) = ctx.strict.as_deref_mut() {
                    s.user_env_open_count -= 1;
                }
                if !uenv.close_toks.is_empty() {
                    let close_toks = if uenv.num_params > 0 {
                        let Some(sub) =
                            substitute_macro_tokens_strict(&uenv.close_toks, &[], ctx, err_off)
                        else {
                            return;
                        };
                        sub
                    } else {
                        uenv.close_toks.to_vec()
                    };
                    let close_bytes: usize = close_toks.iter().map(|t| t.as_str().len()).sum();
                    if !ctx.check_buffer_len(err_off.saturating_add(close_bytes), err_off) {
                        return;
                    }
                    let mut apart_items = Vec::with_capacity(close_toks.len());
                    for tok in close_toks {
                        apart_items.push(StreamItem::Expanded {
                            tok,
                            rel_start: end_rel,
                            src_len: 0,
                            origin_start: end_abs_start,
                            origin_end: end_abs_end,
                        });
                    }
                    let mut apart_stream =
                        TokenStream::from_items_with_end(apart_items, end_abs_end);
                    apart_stream.scope_abs_base = ctx.scope_abs_base;
                    let saved_outer = std::mem::replace(stream, apart_stream);
                    apart_stack.push(SavedApartClose {
                        outer_stream: saved_outer,
                        env_name,
                        end_rel,
                        end_abs_end,
                    });
                    return;
                }
            }
            finish_strict_end_env(
                &env_name,
                end_rel,
                end_abs_end,
                stream,
                mode,
                ctx,
                group_stack,
                items,
                infix,
            )
            .await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn finish_strict_end_env(
    env_name: &str,
    end_rel: u32,
    end_abs_end: u32,
    stream: &mut TokenStream,
    mode: &mut ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    group_stack: &mut Vec<ExpandedGroupFrame>,
    items: &mut Vec<SemanticItem>,
    infix: &mut Option<(Vec<SemanticItem>, PendingInfix)>,
) {
    let Some(frame) = group_stack.pop() else {
        ctx.strict_err_at(
            "MissingBeginExtraEnd",
            format!("Missing \\begin{{{env_name}}} or extra \\end{{{env_name}}}"),
            end_abs_end as usize,
        );
        return;
    };
    let Some(open_name) = frame.user_env_name else {
        ctx.strict_err_at(
            "MissingBeginExtraEnd",
            format!("Missing \\begin{{{env_name}}} or extra \\end{{{env_name}}}"),
            end_abs_end as usize,
        );
        return;
    };
    if open_name != env_name {
        ctx.strict_err_at(
            "EnvBadEnd",
            format!("\\begin{{{open_name}}} ended with \\end{{{env_name}}}"),
            end_abs_end as usize,
        );
        return;
    }

    ctx.depth = ctx.depth.saturating_sub(1);
    if let Some((num_items, inf)) = infix.take() {
        let den_items = std::mem::take(items);
        items.push(build_infix_frac_item(num_items, den_items, inf, ctx));
    }
    let mut sub_items = std::mem::take(items);
    ctx.local_delta = frame.saved_local;
    ctx.local_size_scale = frame.saved_local_sz;
    ctx.sync_env_from_engine();
    if let Some(s) = ctx.strict.as_deref_mut() {
        let _ = s.align_stack.pop();
        s.current_size_scale = frame.parent_size_scale;
        s.operator_letters = frame.parent_op_letters;
        s.is_inner = frame.parent_is_inner;
        s.tag_scope.eqn_nest_start = frame.parent_eqn_flags.0;
        s.tag_scope.eqn_nestable_parent = frame.parent_eqn_flags.1;
        s.tag_scope.eqn_at_root_start = frame.parent_eqn_flags.2;
    }
    *mode = frame.parent_mode;
    *infix = frame.parent_infix;
    *items = frame.parent_items;

    let span_len = end_rel
        .saturating_sub(frame.group_rel_start)
        .max(frame.group_src_len)
        .max(1);
    for sub_it in &mut sub_items {
        let rel_in_grp = sub_it.rel_src_start.saturating_sub(frame.group_rel_start);
        let clamped_rel = rel_in_grp.min(span_len);
        let clamped_len = sub_it.src_len.min(span_len.saturating_sub(clamped_rel));
        *sub_it = rebase_item_span(sub_it.clone(), clamped_rel, clamped_len);
    }

    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let node = Arc::new(SemanticNode::new(
        span_len,
        SemanticKind::Row {
            items: sub_items.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    let base_item = SemanticItem {
        rel_src_start: frame.group_rel_start,
        src_len: span_len,
        node,
    };
    let is_eqn = ctx
        .strict
        .as_ref()
        .is_some_and(|s| s.tag_scope.produced_equation_node);
    let final_item = if is_eqn {
        base_item
    } else {
        attach_trailing_scripts(base_item, stream, *mode, ctx).await
    };
    items.push(final_item);
}

#[allow(clippy::too_many_arguments)]
fn lower_strict_user_env_call(
    env_name: &str,
    uenv: &UserEnvDef,
    begin_rel_start: u32,
    mut cur_end_rel: u32,
    begin_abs_start: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    group_stack: &mut Vec<ExpandedGroupFrame>,
    items: &mut Vec<SemanticItem>,
    infix: &mut Option<(Vec<SemanticItem>, PendingInfix)>,
) {
    let begin_cmd_label = format!("\\begin{{{env_name}}}");
    let mut args: Vec<Vec<CstToken>> = Vec::with_capacity(uenv.num_params as usize);
    if uenv.opt_default.is_some() {
        if let Some((opt_toks, opt_end)) = read_optional_bracket_tokens(stream) {
            cur_end_rel = opt_end;
            args.push(opt_toks);
        } else {
            args.push(uenv.opt_default.as_deref().unwrap_or(&[]).to_vec());
        }
    }
    while args.len() < uenv.num_params as usize {
        let Some((arg_toks, arg_end)) = read_braced_or_single_tokens(stream, cur_end_rel) else {
            ctx.strict_err_at(
                "MissingArgFor",
                format!("Missing argument for {begin_cmd_label}"),
                stream.err_offset(ctx),
            );
            return;
        };
        cur_end_rel = arg_end;
        args.push(arg_toks);
    }
    let begin_abs_end = stream.last_abs_end;

    if ctx.depth >= MAX_NESTING {
        ctx.strict_err_at(
            "MaxMacroSub2",
            "MathJax maximum substitution count exceeded; is there a recursive latex environment?",
            begin_abs_end as usize,
        );
        return;
    }

    let open_toks = if uenv.num_params > 0 {
        let Some(sub) =
            substitute_macro_tokens_strict(&uenv.open_toks, &args, ctx, begin_abs_end as usize)
        else {
            return;
        };
        if substitute_macro_tokens_strict(&uenv.close_toks, &[], ctx, begin_abs_end as usize)
            .is_none()
        {
            return;
        }
        sub
    } else {
        uenv.open_toks.to_vec()
    };

    let open_bytes: usize = open_toks.iter().map(|t| t.as_str().len()).sum();
    if !ctx.check_buffer_len(
        open_bytes.saturating_add(stream.remaining_byte_len()),
        begin_abs_end as usize,
    ) {
        return;
    }

    let (parent_size_scale, parent_op_letters, parent_is_inner, parent_eqn_flags) = ctx
        .strict
        .as_deref_mut()
        .map_or((1.0, false, false, (false, false, false)), |s| {
            s.user_env_open_count = s.user_env_open_count.saturating_add(1);
            if !items.is_empty()
                && let Some(al) = s.align_stack.last_mut()
            {
                al.cell_has_items = true;
            }
            s.align_stack.push(AlignmentCtx {
                env_kind: "beginEnv".into(),
                ..AlignmentCtx::default()
            });
            let pin = std::mem::replace(&mut s.is_inner, true);
            let pns = std::mem::replace(&mut s.tag_scope.eqn_nest_start, false);
            let pnp = std::mem::replace(&mut s.tag_scope.eqn_nestable_parent, false);
            let prs = std::mem::replace(&mut s.tag_scope.eqn_at_root_start, false);
            (
                s.current_size_scale,
                s.operator_letters,
                pin,
                (pns, pnp, prs),
            )
        });

    let call_len = cur_end_rel.saturating_sub(begin_rel_start).max(1);
    ctx.depth += 1;
    ctx.max_abs_depth = ctx.max_abs_depth.max(ctx.depth);
    group_stack.push(ExpandedGroupFrame {
        user_env_name: Some(env_name.to_owned()),
        outer_stream: None,
        parent_items: std::mem::take(items),
        parent_infix: infix.take(),
        parent_mode: mode,
        parent_size_scale,
        parent_op_letters,
        parent_is_inner,
        parent_eqn_flags,
        saved_env: MacroEnv::new(),
        saved_local: ctx.local_delta.clone(),
        saved_global: MacroDelta::default(),
        saved_local_sz: ctx.local_size_scale,
        group_rel_start: begin_rel_start,
        group_src_len: call_len,
        in_text: mode.in_text,
    });

    if !open_toks.is_empty() {
        stream.push_expanded_tokens_with_origin(
            &open_toks,
            begin_rel_start,
            call_len,
            begin_abs_start,
            begin_abs_end,
        );
    }
}

#[allow(clippy::too_many_arguments)]
async fn lower_strict_expanded_builtin_env(
    env_name: &str,
    owner_pkg: &'static str,
    begin_rel_start: u32,
    cur_end_rel: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
    at_outer_group_level: bool,
) {
    let Some((hdr_src, after_hdr_rel)) =
        env_grid::validate_strict_builtin_env_header(env_name, cur_end_rel, stream, ctx)
    else {
        return;
    };
    let Some((body_items, end_rel, _end_abs_start, end_abs_end)) =
        collect_strict_env_body_items(env_name, stream, after_hdr_rel, ctx)
    else {
        return;
    };
    let mut body_text = String::new();
    let mut prev_was_ctrl_word = false;
    for b_it in &body_items {
        let piece = match b_it {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if prev_was_ctrl_word
            && piece
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            body_text.push(' ');
        }
        prev_was_ctrl_word = b_it
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord);
        body_text.push_str(&piece);
    }
    let full_src = format!("\\begin{{{env_name}}}{hdr_src}{body_text}\\end{{{env_name}}}");
    let (parsed, _) = crate::cst::parse_cst(&full_src);
    let Some(env_cst) = parsed.children.first().and_then(CstElement::as_node) else {
        return;
    };
    if env_cst.kind != NodeKind::EnvScope {
        // Unbalanced `{` or `}` inside expanded builtin env body!
        // Lower body cells in a check pass with `EnclosingBoundary::EndEnv` to produce the exact MathJax error!
        let mut chk_stream = TokenStream::from_items_with_end(body_items, end_abs_end);
        chk_stream.scope_abs_base = ctx.scope_abs_base;
        let saved = ctx.strict.as_deref_mut().map(|s| {
            let pb = std::mem::replace(
                &mut s.enclosing_boundary,
                EnclosingBoundary::EndEnv {
                    name: env_name.to_owned(),
                    end_off: end_abs_end,
                },
            );
            let pfb = s.fallback_err_offset.replace(end_abs_end as usize);
            (pb, pfb)
        });
        while chk_stream.peek().is_some() && !ctx.has_strict_err() {
            let _ =
                lower_stream_until_scoped(&mut chk_stream, mode, ctx, StopCond::TableCell, true)
                    .await;
        }
        if let (Some((pb, pfb)), Some(s)) = (saved, ctx.strict.as_deref_mut()) {
            s.enclosing_boundary = pb;
            s.fallback_err_offset = pfb;
        }
        if !ctx.has_strict_err() {
            ctx.strict_err_at(
                "MissingBeginExtraEnd",
                format!("Missing \\begin{{{env_name}}} or extra \\end{{{env_name}}}"),
                end_abs_end as usize,
            );
        }
        return;
    }

    let prev_fb = ctx
        .strict
        .as_deref_mut()
        .and_then(|s| s.fallback_err_offset.replace(end_abs_end as usize));
    let prev_root_start = ctx.strict.as_deref_mut().map(|s| {
        let ok = s.tag_scope.eqn_at_root_start && items.is_empty() && at_outer_group_level;
        std::mem::replace(&mut s.tag_scope.eqn_at_root_start, ok)
    });

    let lowered = env_grid::lower_env_scope_strict(env_cst, owner_pkg, mode, ctx).await;

    let is_eqn = ctx
        .strict
        .as_ref()
        .is_some_and(|s| s.tag_scope.produced_equation_node);
    if let Some(s) = ctx.strict.as_deref_mut() {
        s.fallback_err_offset = prev_fb;
        if let Some(prev) = prev_root_start {
            s.tag_scope.eqn_at_root_start = prev && items.is_empty() && !is_eqn;
        }
    }
    if ctx.has_strict_err() {
        return;
    }

    let total_span_len = end_rel.saturating_sub(begin_rel_start).max(1);
    let remapped = remap_synthetic_node(&lowered, total_span_len);
    let base_item = SemanticItem {
        rel_src_start: begin_rel_start,
        src_len: total_span_len,
        node: remapped,
    };
    let final_item = if is_eqn {
        base_item
    } else {
        attach_trailing_scripts(base_item, stream, mode, ctx).await
    };
    items.push(final_item);
}

fn collect_strict_env_body_items(
    target_env: &str,
    stream: &mut TokenStream,
    initial_end_rel: u32,
    ctx: &mut LowerCtx<'_, '_>,
) -> Option<(Vec<StreamItem>, u32, u32, u32)> {
    let mut out: Vec<StreamItem> = Vec::new();
    let mut env_stack: Vec<String> = vec![target_env.to_owned()];
    let mut max_end_rel = initial_end_rel;

    while let Some(item) = stream.next() {
        max_end_rel = max_end_rel.max(item.rel_start().saturating_add(item.src_len()));
        let kw_kind = item
            .as_token()
            .filter(|t| t.kind() == TokenKind::ControlWord)
            .and_then(|t| match t.as_str() {
                "\\begin" => Some((true, false)),
                "\\end" => Some((false, false)),
                "\\@enduserenv" => Some((false, true)),
                _ => None,
            });
        let Some((is_begin, already_closed)) = kw_kind else {
            out.push(item);
            continue;
        };

        let kw_abs_start = item.abs_start(ctx.scope_abs_base);
        let kw_rel_end = item.rel_start().saturating_add(item.src_len());
        // Peek/consume `{name}` after `\begin` or `\end`!
        let mut consumed_tag_items = vec![item];
        while stream.peek().is_some_and(StreamItem::is_ws_or_comment) {
            if let Some(ws) = stream.next() {
                max_end_rel = max_end_rel.max(ws.rel_start().saturating_add(ws.src_len()));
                consumed_tag_items.push(ws);
            }
        }
        let Some((raw_name, tag_end_rel, tag_items)) = read_env_tag_from_stream(stream, kw_rel_end)
        else {
            ctx.strict_err_at(
                "MissingArgFor",
                if is_begin {
                    "Missing argument for \\begin"
                } else {
                    "Missing argument for \\end"
                },
                stream.err_offset(ctx),
            );
            return None;
        };
        max_end_rel = max_end_rel.max(tag_end_rel);
        let tag_abs_end = stream.last_abs_end;
        let name = raw_name.trim().to_owned();
        if name.contains('\\') {
            ctx.strict_err_at(
                "InvalidEnv",
                format!("Invalid environment name '{name}'"),
                tag_abs_end as usize,
            );
            return None;
        }

        if is_begin {
            env_stack.push(name);
            out.extend(consumed_tag_items);
            out.extend(tag_items);
        } else {
            if !already_closed
                && env_stack.last().map(String::as_str) != Some(name.as_str())
                && ctx
                    .strict
                    .as_ref()
                    .is_some_and(|s| s.user_env_open_count > 0)
            {
                let uenv_opt = match ctx
                    .engine
                    .as_deref_mut()
                    .map(|e| e.resolve_env(&name, tag_abs_end as usize))
                {
                    Some(Ok(pkg_catalog::EnvLookup::UserEnv(u))) => Some(u),
                    Some(Err(e)) => {
                        ctx.record_strict_error(e);
                        return None;
                    }
                    _ => None,
                };
                if let Some(uenv) = uenv_opt {
                    if !ctx.check_max_macros(false, tag_abs_end as usize) {
                        return None;
                    }
                    if let Some(s) = ctx.strict.as_deref_mut() {
                        s.user_env_open_count -= 1;
                    }
                    let close_toks = if uenv.num_params > 0 {
                        substitute_macro_tokens_strict(
                            &uenv.close_toks,
                            &[],
                            ctx,
                            tag_abs_end as usize,
                        )?
                    } else {
                        uenv.close_toks.to_vec()
                    };
                    let close_bytes: usize = close_toks.iter().map(|t| t.as_str().len()).sum();
                    if !ctx.check_buffer_len(
                        (tag_abs_end as usize).saturating_add(close_bytes),
                        tag_abs_end as usize,
                    ) {
                        return None;
                    }
                    let call_rel = consumed_tag_items
                        .first()
                        .map_or(initial_end_rel, StreamItem::rel_start);
                    let call_len = tag_end_rel.saturating_sub(call_rel);
                    let mut post_toks =
                        vec![CstToken::new(TokenKind::ControlWord, "\\@enduserenv")];
                    post_toks.extend(crate::cst::lex_tokens(&format!("{{{name}}}")));
                    stream.push_expanded_tokens_with_origin(
                        &post_toks,
                        call_rel,
                        call_len,
                        kw_abs_start,
                        tag_abs_end,
                    );
                    if !close_toks.is_empty() {
                        stream.push_expanded_tokens_with_origin(
                            &close_toks,
                            call_rel,
                            call_len,
                            kw_abs_start,
                            tag_abs_end,
                        );
                    }
                    continue;
                }
            }
            let expected = env_stack.pop().unwrap_or_default();
            if expected != name {
                // Check if `out` has an unclosed `{` before this mismatched `\end` (`\begin{a} { \end{b}` -> `MissingBeginExtraEnd` on `b`!).
                if has_unclosed_open_brace(&out) {
                    ctx.strict_err_at(
                        "MissingBeginExtraEnd",
                        format!("Missing \\begin{{{name}}} or extra \\end{{{name}}}"),
                        tag_abs_end as usize,
                    );
                } else {
                    ctx.strict_err_at(
                        "EnvBadEnd",
                        format!("\\begin{{{expected}}} ended with \\end{{{name}}}"),
                        tag_abs_end as usize,
                    );
                }
                return None;
            }
            if env_stack.is_empty() {
                return Some((out, max_end_rel, kw_abs_start, tag_abs_end));
            }
            out.extend(consumed_tag_items);
            out.extend(tag_items);
        }
    }

    let missing_name = env_stack.last().map_or(target_env, String::as_str);
    let off = ctx
        .strict
        .as_ref()
        .map_or(stream.last_abs_end as usize, |s| {
            s.fallback_err_offset.unwrap_or(s.source_len)
        });
    if has_unclosed_open_brace(&out) {
        ctx.strict_err_at(
            "ExtraOpenMissingClose",
            "Extra open brace or missing close brace",
            off,
        );
    } else {
        ctx.strict_err_at(
            "EnvMissingEnd",
            format!("Missing \\end{{{missing_name}}}"),
            off,
        );
    }
    None
}

fn has_unclosed_open_brace(items: &[StreamItem]) -> bool {
    let mut depth = 0isize;
    for it in items {
        if let Some(tok) = it.as_token() {
            match tok.kind() {
                TokenKind::OpenBrace => depth += 1,
                TokenKind::CloseBrace => depth = (depth - 1).max(0),
                _ => {}
            }
        }
    }
    depth > 0
}

fn read_env_tag_from_stream(
    stream: &mut TokenStream,
    fallback_end: u32,
) -> Option<(String, u32, Vec<StreamItem>)> {
    let next = stream.next()?;
    let end_rel = next
        .rel_start()
        .saturating_add(next.src_len())
        .max(fallback_end);
    match &next {
        StreamItem::Cst {
            elem: CstElement::Node(n),
            ..
        } if n.kind == NodeKind::BraceScope => {
            let full = n.reconstruct_text();
            let inner = full
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .unwrap_or(&full)
                .to_owned();
            Some((inner, end_rel, vec![next]))
        }
        _ => {
            let tok = next.as_token()?.clone();
            if tok.kind() == TokenKind::CloseBrace {
                return None;
            }
            if tok.kind() != TokenKind::OpenBrace {
                return Some((tok.as_str().to_owned(), end_rel, vec![next]));
            }
            let mut collected = vec![next];
            let mut text = String::new();
            let mut depth = 1usize;
            let mut cur_end = end_rel;
            while let Some(it) = stream.next() {
                cur_end = cur_end.max(it.rel_start().saturating_add(it.src_len()));
                match &it {
                    StreamItem::Cst {
                        elem: CstElement::Node(n),
                        ..
                    } => {
                        text.push_str(&n.reconstruct_text());
                        collected.push(it);
                    }
                    _ => {
                        if let Some(t) = it.as_token() {
                            match t.kind() {
                                TokenKind::OpenBrace => depth += 1,
                                TokenKind::CloseBrace => {
                                    depth -= 1;
                                    if depth == 0 {
                                        collected.push(it);
                                        return Some((text, cur_end, collected));
                                    }
                                }
                                _ => {}
                            }
                            text.push_str(t.as_str());
                        }
                        collected.push(it);
                    }
                }
            }
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn lower_session_expanded_user_env(
    env_name: &str,
    uenv: &UserEnvDef,
    begin_rel_start: u32,
    mut cur_end_rel: u32,
    stream: &mut TokenStream,
    mode: ScopeMode,
    ctx: &mut LowerCtx<'_, '_>,
    items: &mut Vec<SemanticItem>,
) {
    let mut args: Vec<Vec<CstToken>> = Vec::with_capacity(uenv.num_params as usize);
    if uenv.opt_default.is_some() {
        if let Some((opt_toks, opt_end)) = read_optional_bracket_tokens(stream) {
            cur_end_rel = opt_end;
            args.push(opt_toks);
        } else {
            args.push(uenv.opt_default.as_deref().unwrap_or(&[]).to_vec());
        }
    }
    while args.len() < uenv.num_params as usize {
        let Some((arg_toks, arg_end)) = read_braced_or_single_tokens(stream, cur_end_rel) else {
            return;
        };
        cur_end_rel = arg_end;
        args.push(arg_toks);
    }
    let Some((body_str, total_end_rel)) =
        collect_stream_until_matching_end(env_name, stream, cur_end_rel, ctx)
    else {
        return;
    };
    let open_toks = substitute_macro_tokens(&uenv.open_toks, &args).unwrap_or_default();
    let close_toks = substitute_macro_tokens(&uenv.close_toks, &[]).unwrap_or_default();
    let mut all_toks = open_toks;
    all_toks.extend(crate::cst::lex_tokens(&body_str));
    all_toks.extend(close_toks);
    let span_len = total_end_rel.saturating_sub(begin_rel_start).max(1);
    let abs_s = ctx.scope_abs_base.saturating_add(begin_rel_start);
    let mut sub_stream = TokenStream::from_expanded_tokens_with_origin(
        &all_toks,
        0,
        span_len,
        abs_s,
        abs_s.saturating_add(span_len),
    );
    sub_stream.scope_abs_base = ctx.scope_abs_base;
    let saved = ctx.enter_local_group();
    let sub_items = lower_stream_until_scoped(&mut sub_stream, mode, ctx, StopCond::None, true)
        .await
        .0;
    ctx.exit_local_group(saved);
    ctx.counts.ir_rebuilt = ctx.counts.ir_rebuilt.saturating_add(1);
    let node = Arc::new(SemanticNode::new(
        span_len,
        SemanticKind::Row {
            items: sub_items.into(),
            is_brace_scope: true,
            edit_zone: false,
        },
    ));
    let base_item = SemanticItem {
        rel_src_start: begin_rel_start,
        src_len: span_len,
        node,
    };
    let scripted = attach_trailing_scripts(base_item, stream, mode, ctx).await;
    items.push(scripted);
}

fn collect_stream_until_matching_end(
    target_env: &str,
    stream: &mut TokenStream,
    initial_end_rel: u32,
    _ctx: &mut LowerCtx<'_, '_>,
) -> Option<(String, u32)> {
    let mut out = String::new();
    let mut depth = 1usize;
    let mut max_end_rel = initial_end_rel;
    let mut prev_ctrl = false;
    while let Some(item) = stream.next() {
        max_end_rel = max_end_rel.max(item.rel_start().saturating_add(item.src_len()));
        if let Some(tok) = item.as_token()
            && tok.kind() == TokenKind::ControlWord
            && matches!(tok.as_str(), "\\begin" | "\\end")
        {
            let is_begin = tok.as_str() == "\\begin";
            stream.skip_ws_and_comments();
            if let Some((raw_name, tag_end, _)) = read_env_tag_from_stream(stream, max_end_rel) {
                max_end_rel = max_end_rel.max(tag_end);
                let name = raw_name.trim();
                if is_begin && name == target_env {
                    depth += 1;
                } else if !is_begin && name == target_env {
                    depth -= 1;
                    if depth == 0 {
                        return Some((out, max_end_rel));
                    }
                }
                if prev_ctrl {
                    out.push(' ');
                }
                out.push_str(if is_begin { "\\begin{" } else { "\\end{" });
                out.push_str(name);
                out.push('}');
                prev_ctrl = false;
                continue;
            }
        }
        let piece = match &item {
            StreamItem::Cst { elem, .. } => match elem {
                CstElement::Token(t) => t.as_str().to_owned(),
                CstElement::Node(n) => n.reconstruct_text(),
            },
            StreamItem::Expanded { tok, .. } => tok.as_str().to_owned(),
        };
        if prev_ctrl
            && piece
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
        {
            out.push(' ');
        }
        prev_ctrl = item
            .as_token()
            .is_some_and(|t| t.kind() == TokenKind::ControlWord);
        out.push_str(&piece);
    }
    None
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

fn collect_expanded_brace_substream(
    stream: &mut TokenStream,
    span_len: u32,
    open_abs_end: u32,
    scope_abs_base: u32,
) -> TokenStream {
    let mut items = Vec::new();
    let mut depth = 1usize;
    while let Some(item) = stream.next() {
        let it_abs_s = item.abs_start(scope_abs_base);
        let it_abs_e = item.abs_end(scope_abs_base);
        match item {
            StreamItem::Cst { elem, .. } => match elem {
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
                    items.push(StreamItem::Expanded {
                        tok: t,
                        rel_start: 0,
                        src_len: span_len,
                        origin_start: it_abs_s,
                        origin_end: it_abs_e,
                    });
                }
                CstElement::Node(n) => {
                    for t in crate::cst::lex_tokens(&n.reconstruct_text()) {
                        items.push(StreamItem::Expanded {
                            tok: t,
                            rel_start: 0,
                            src_len: span_len,
                            origin_start: it_abs_s,
                            origin_end: it_abs_e,
                        });
                    }
                }
            },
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
                items.push(StreamItem::Expanded {
                    tok,
                    rel_start: 0,
                    src_len: span_len,
                    origin_start: it_abs_s,
                    origin_end: it_abs_e,
                });
            }
        }
    }
    let mut ts = TokenStream::from_items_with_end(items, open_abs_end);
    ts.scope_abs_base = scope_abs_base;
    ts
}

fn collect_expanded_cmd_substream(
    stream: &mut TokenStream,
    rel_start: u32,
    src_len: u32,
    open_abs_end: u32,
    scope_abs_base: u32,
) -> (TokenStream, u32) {
    let mut raw: Vec<(CstToken, u32, u32)> = Vec::new();
    let mut depth = 1usize;
    let mut max_end = rel_start.saturating_add(src_len);
    while let Some(item) = stream.next() {
        max_end = max_end.max(item.rel_start().saturating_add(item.src_len()));
        let it_abs_s = item.abs_start(scope_abs_base);
        let it_abs_e = item.abs_end(scope_abs_base);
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
                    raw.push((t, it_abs_s, it_abs_e));
                }
                CstElement::Node(n) => {
                    for t in crate::cst::lex_tokens(&n.reconstruct_text()) {
                        raw.push((t, it_abs_s, it_abs_e));
                    }
                }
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
                raw.push((tok, it_abs_s, it_abs_e));
            }
        }
    }
    let span_len = max_end.saturating_sub(rel_start).max(src_len);
    let items: Vec<StreamItem> = raw
        .into_iter()
        .map(|(tok, origin_start, origin_end)| StreamItem::Expanded {
            tok,
            rel_start: 0,
            src_len: span_len,
            origin_start,
            origin_end,
        })
        .collect();
    let mut ts = TokenStream::from_items_with_end(items, open_abs_end);
    ts.scope_abs_base = scope_abs_base;
    (ts, span_len)
}

// Include helper sub-implementations in modular companion files.
#[path = "commands.rs"]
mod commands;
use commands::*;

#[path = "env_grid.rs"]
mod env_grid;
use env_grid::lower_env_scope_node;
