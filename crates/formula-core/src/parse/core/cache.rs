//! Entry-style `ParseCache` with structural collision verification, `ChunkEnvDelta` replay,
//! `HAS_CONTAINER_STATE` guard, resource `BudgetLedger`, and $O(1)$ `(owner_id, EnvEpoch)` validation (§5.3).

use std::collections::HashMap;
use std::sync::Arc;

use crate::ir::{EmUnit, ONE_EM, PaintToken};
use crate::parse::core::env::{BindingEnv, ChunkEnvDelta, CompactReadSet};
use crate::parse::element::{LexMode, StyleMutation};
use crate::parse::notice::Notice;
use crate::parse::symbol::RelSymbolDelta;
use crate::parse::tree::{NodeFlags, SyntaxChunk, SyntaxNode};
use crate::semantic::{FontChoice, MathLevel, SemanticItem, SemanticNode};

/// Maximum logical TeX group/argument nesting depth (`docs/mathjax-architecture.md:193`).
pub(crate) const MAX_NESTING: u16 = 800;
pub(crate) const DEFAULT_MAX_MACROS: u32 = 1_000;
pub(crate) const DEFAULT_MAX_BUFFER: u32 = 5 * 1024;

/// Complete entry/exit style snapshot of a math/text list chunk (`§3.1, §5.3`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ScopeStyle {
    pub(crate) math_level: MathLevel,
    pub(crate) cramped: bool,
    pub(crate) font: FontChoice,
    pub(crate) bold_mode: bool,
    pub(crate) in_text: bool,
    pub(crate) size_scale: EmUnit,
    pub(crate) ink: PaintToken,
    pub(crate) non_script_pending: bool,
}

impl Default for ScopeStyle {
    #[inline]
    fn default() -> Self {
        Self::for_math_level(MathLevel::Disp)
    }
}

impl ScopeStyle {
    #[inline]
    pub(crate) const fn for_math_level(level: MathLevel) -> Self {
        Self {
            math_level: level,
            cramped: false,
            font: FontChoice::DefaultMath,
            bold_mode: false,
            in_text: false,
            size_scale: ONE_EM,
            ink: PaintToken::Inherit,
            non_script_pending: false,
        }
    }

    #[inline]
    pub(crate) const fn script_child(self, is_sub: bool) -> Self {
        let next_lvl = match self.math_level {
            MathLevel::Disp | MathLevel::Inline => MathLevel::Script,
            MathLevel::Script | MathLevel::SubScript => MathLevel::SubScript,
        };
        Self {
            math_level: next_lvl,
            cramped: self.cramped || is_sub,
            non_script_pending: false,
            ..self
        }
    }

    #[inline]
    pub(crate) const fn apply_mutation(mut self, m: StyleMutation) -> Self {
        match m {
            StyleMutation::MathStyle { level, cramped } => {
                self.math_level = level;
                if let Some(c) = cramped {
                    self.cramped = c;
                }
                self.non_script_pending = false;
            }
            StyleMutation::NonScript => {
                self.non_script_pending = true;
            }
            StyleMutation::Font(fc) => {
                self.font = fc;
                self.non_script_pending = false;
            }
            StyleMutation::BoldMode(b) => {
                self.bold_mode = b;
                self.non_script_pending = false;
            }
            StyleMutation::SizeScale(sc) => {
                self.size_scale = sc;
                self.non_script_pending = false;
            }
            StyleMutation::Ink(p) => {
                self.ink = p;
                self.non_script_pending = false;
            }
        }
        self
    }
}

/// Cumulative resource cost of a parsed chunk/subtree (`maxMacros`, `maxBuffer`, work steps).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BudgetCost {
    pub(crate) expansions: u32,
    pub(crate) peak_buffer_bytes: u32,
    pub(crate) work_steps: u32,
}

/// Active formula-wide resource budget ledger (`docs/mathjax-architecture.md:193-194`).
#[derive(Copy, Clone, Debug)]
pub(crate) struct BudgetLedger {
    pub(crate) max_nesting: u16,
    pub(crate) max_macros: u32,
    pub(crate) max_buffer: u32,
    pub(crate) used_expansions: u32,
    pub(crate) work_steps: u32,
}

impl Default for BudgetLedger {
    #[inline]
    fn default() -> Self {
        Self {
            max_nesting: MAX_NESTING,
            max_macros: DEFAULT_MAX_MACROS,
            max_buffer: DEFAULT_MAX_BUFFER,
            used_expansions: 0,
            work_steps: 0,
        }
    }
}

impl BudgetLedger {
    #[inline]
    pub(crate) const fn can_reuse(&self, cost: &BudgetCost, tail_bytes_after_chunk: u32) -> bool {
        let peak_in_formula = if cost.expansions == 0 {
            0
        } else {
            cost.peak_buffer_bytes
                .saturating_add(tail_bytes_after_chunk)
        };
        self.used_expansions.saturating_add(cost.expansions) <= self.max_macros
            && peak_in_formula <= self.max_buffer
    }

    #[inline]
    pub(crate) fn apply(&mut self, cost: &BudgetCost) {
        self.used_expansions = self.used_expansions.saturating_add(cost.expansions);
        self.work_steps = self.work_steps.saturating_add(cost.work_steps);
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
struct CacheBucketKey {
    green_hash128: u128,
    config_hash128: u128,
    mode: LexMode,
    entry_style: ScopeStyle,
}

#[derive(Clone, Debug)]
pub(crate) struct ParseCacheEntry {
    pub(crate) green: Arc<SyntaxChunk>,
    pub(crate) sem_items: Arc<[SemanticItem]>,
    /// Retained `(Arc<SyntaxNode>, Arc<SemanticNode>)` entries inside `green` (`Claude #4872755585`).
    pub(crate) sem_nodes: Arc<[(Arc<SyntaxNode>, Arc<SemanticNode>)]>,
    pub(crate) entry_config_hash128: u128,
    pub(crate) exit_style: ScopeStyle,
    pub(crate) max_rel_depth: u16,
    pub(crate) cost: BudgetCost,
    pub(crate) read_set: CompactReadSet,
    pub(crate) env_delta: Option<Arc<ChunkEnvDelta>>,
    /// Notices stored at chunk-relative byte offsets (`0..green.summary.byte_len`).
    pub(crate) rel_notices: Arc<[Notice]>,
    pub(crate) rel_symbols: Option<Arc<RelSymbolDelta>>,
    pub(crate) verified_owner_id: u64,
    pub(crate) verified_witness128: u128,
}

/// Instance-owned collision-verified `ParseCache` (`&mut Session` / `&mut Document`, `0` interior mutability).
#[derive(Clone, Debug)]
pub(crate) struct ParseCache {
    owner_id: u64,
    buckets: HashMap<CacheBucketKey, Vec<ParseCacheEntry>>,
    max_entries: usize,
    total_entries: usize,
}

impl Default for ParseCache {
    fn default() -> Self {
        Self::new(1)
    }
}

impl ParseCache {
    pub(crate) fn new(owner_id: u64) -> Self {
        Self {
            owner_id,
            buckets: HashMap::new(),
            max_entries: 4096,
            total_entries: 0,
        }
    }

    #[inline]
    pub(crate) const fn owner_id(&self) -> u64 {
        self.owner_id
    }

    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.total_entries
    }

    pub(crate) fn clear(&mut self) {
        self.buckets.clear();
        self.total_entries = 0;
    }

    /// Probes `ParseCache` for `candidate`, enforcing:
    /// 1. `!(HAS_CONTAINER_STATE | HAS_NOTICE)` exclusion (`Codex #4870608962`, `Claude #4872751323`),
    /// 2. Full structural green collision verification (`SyntaxChunk::green_eq`) & non-binding `config_hash128` match,
    /// 3. `BudgetLedger` (including formula-wide `tail_bytes_after_chunk`) & `MAX_NESTING` bounds,
    /// 4. $O(1)$ `(owner_id, state_witness128)` witness or `CompactReadSet::matches_exact` promotion!
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn probe(
        &mut self,
        candidate: &Arc<SyntaxChunk>,
        mode: LexMode,
        entry_style: ScopeStyle,
        logical_depth: u16,
        budget: &BudgetLedger,
        tail_bytes_after_chunk: u32,
        env: &BindingEnv,
    ) -> Option<ParseCacheEntry> {
        if candidate.flags().intersects(NodeFlags::UNCACHEABLE_FLAGS) {
            return None;
        }
        let key = CacheBucketKey {
            green_hash128: candidate.hash128,
            config_hash128: env.non_binding_config_hash128(),
            mode,
            entry_style,
        };
        let list = self.buckets.get_mut(&key)?;
        let cur_witness = env.state_witness128();
        for entry in list.iter_mut() {
            if entry.read_set.is_unreusable() {
                continue;
            }
            if logical_depth.saturating_add(entry.max_rel_depth) > budget.max_nesting {
                continue;
            }
            if !budget.can_reuse(&entry.cost, tail_bytes_after_chunk) {
                continue;
            }
            // Mandatory structural green collision verification:
            if !SyntaxChunk::green_eq(&entry.green, candidate) {
                continue;
            }
            // O(1) `(owner_id, state_witness128)` witness check, falling back to `CompactReadSet::matches_exact`:
            let env_ok = if entry.verified_owner_id != 0
                && entry.verified_owner_id == env.owner_id
                && entry.verified_witness128 == cur_witness
            {
                true
            } else if entry.read_set.matches_exact(env) {
                if entry.env_delta.is_none() {
                    entry.verified_owner_id = env.owner_id;
                    entry.verified_witness128 = cur_witness;
                }
                true
            } else {
                false
            };
            if env_ok {
                return Some(entry.clone());
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn insert(
        &mut self,
        mode: LexMode,
        entry_style: ScopeStyle,
        entry: ParseCacheEntry,
    ) {
        if entry.green.flags().intersects(NodeFlags::UNCACHEABLE_FLAGS)
            || entry.read_set.is_unreusable()
            || !entry.rel_notices.is_empty()
            || !entry.green.summary.dyck.is_neutral()
        {
            return;
        }
        if self.total_entries >= self.max_entries {
            self.clear();
        }
        let key = CacheBucketKey {
            green_hash128: entry.green.hash128,
            config_hash128: entry.entry_config_hash128,
            mode,
            entry_style,
        };
        let bucket = self.buckets.entry(key).or_default();
        if let Some(existing) = bucket.iter_mut().find(|e| {
            Arc::ptr_eq(&e.green, &entry.green) || SyntaxChunk::green_eq(&e.green, &entry.green)
        }) {
            *existing = entry;
            return;
        }
        if bucket.len() < 4 {
            bucket.push(entry);
            self.total_entries += 1;
        }
    }
}
