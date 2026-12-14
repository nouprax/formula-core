//! Multi-namespace TeX symbol interning, macro algebraic summaries, and lexical `SymbolTable`
//! powering go-to-definition, find-references, safe scoped rename, and hover expansion traces.

use std::collections::HashMap;
use std::sync::Arc;

use super::element::BarrierMask;
use super::notice::{ParseHasher128, RelSpan, TextSpan};

/// Distinct symbol namespace (`\foo` vs `\begin{foo}` vs `\label{foo}` vs `\color{foo}`).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct NamespaceId(pub(crate) u8);

impl NamespaceId {
    pub(crate) const CONTROL_SEQ: Self = Self(0);
    pub(crate) const ENVIRONMENT: Self = Self(1);
    pub(crate) const LABEL: Self = Self(2);
    pub(crate) const COLOR: Self = Self(3);
    pub(crate) const TAG_FORM: Self = Self(4);
    pub(crate) const COUNTER: Self = Self(5);
    pub(crate) const PACKAGE: Self = Self(6);
    pub(crate) const DELIMITER: Self = Self(7);
    pub(crate) const COLUMN_SPEC: Self = Self(8);
    pub(crate) const ACTIVE_CHAR: Self = Self(9);
    pub(crate) const COUNT: usize = 10;
}

/// Instance-scoped interned symbol identifier (zero process-global interner state).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SymbolId(pub(crate) u32);

/// Interner-independent symbol key `(hash64, Arc<str>)` used across snapshots in `ParseCache`
/// (`CompactReadSet`, `ChunkEnvDelta`, `RelSymbolDelta`), eliminating cross-clone `RwLock` sharing
/// (`Claude #4874302324`, `INV-9`).
#[derive(Clone, Debug)]
pub(crate) struct SymKey {
    pub(crate) hash64: u64,
    pub(crate) name: Arc<str>,
}

impl SymKey {
    #[inline]
    pub(crate) fn compute_hash64(text: &str) -> u64 {
        let mut h = ParseHasher128::new(0x5359_4D5F_4B45_5931);
        h.write_bytes(text.as_bytes());
        h.finish() as u64
    }

    #[inline]
    pub(crate) fn from_str(text: &str) -> Self {
        Self {
            hash64: Self::compute_hash64(text),
            name: Arc::from(text),
        }
    }

    #[inline]
    pub(crate) fn from_arc(name: Arc<str>) -> Self {
        let hash64 = Self::compute_hash64(&name);
        Self { hash64, name }
    }
}

impl PartialEq for SymKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.hash64 == other.hash64
            && (Arc::ptr_eq(&self.name, &other.name) || *self.name == *other.name)
    }
}

impl Eq for SymKey {}

impl std::hash::Hash for SymKey {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash64);
    }
}

/// Lock-free CoW value-type string interner for TeX control sequences, environment names,
/// labels, colors, tag forms, counters, and package names (`Claude #4874302324`, `INV-9`).
#[derive(Clone, Debug, Default)]
pub(crate) struct SymbolInterner {
    to_id: Arc<HashMap<Arc<str>, SymbolId>>,
    entries: Arc<Vec<SymKey>>,
}

impl SymbolInterner {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn intern(&mut self, text: &str) -> SymbolId {
        if let Some(&id) = self.to_id.get(text) {
            return id;
        }
        let id = SymbolId(self.entries.len() as u32);
        let key = SymKey::from_str(text);
        let arc = Arc::clone(&key.name);
        Arc::make_mut(&mut self.entries).push(key);
        Arc::make_mut(&mut self.to_id).insert(arc, id);
        id
    }

    pub(crate) fn intern_sym_key(&mut self, key: &SymKey) -> SymbolId {
        if let Some(&id) = self.to_id.get(key.name.as_ref()) {
            return id;
        }
        let id = SymbolId(self.entries.len() as u32);
        let arc = Arc::clone(&key.name);
        Arc::make_mut(&mut self.entries).push(key.clone());
        Arc::make_mut(&mut self.to_id).insert(arc, id);
        id
    }

    #[inline]
    pub(crate) fn lookup(&self, text: &str) -> Option<SymbolId> {
        self.to_id.get(text).copied()
    }

    #[inline]
    pub(crate) fn resolve(&self, id: SymbolId) -> &str {
        self.entries
            .get(id.0 as usize)
            .map_or("", |k| k.name.as_ref())
    }

    #[inline]
    pub(crate) fn resolve_arc(&self, id: SymbolId) -> Arc<str> {
        self.entries
            .get(id.0 as usize)
            .map(|k| Arc::clone(&k.name))
            .unwrap_or_else(|| Arc::from(""))
    }

    #[inline]
    pub(crate) fn sym_key(&self, id: SymbolId) -> SymKey {
        self.entries
            .get(id.0 as usize)
            .cloned()
            .unwrap_or_else(|| SymKey::from_str(""))
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Syntax-agnostic typed delimiter opener classification used in [`MacroShapeSummary`] and `DyckSummary`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum GroupOpenTag {
    #[default]
    Brace,
    Custom(u16),
    Named(u16, SymbolId),
}

impl GroupOpenTag {
    #[inline]
    pub(crate) fn write_hash(self, h: &mut ParseHasher128) {
        match self {
            Self::Brace => h.write_u8(1),
            Self::Custom(kind) => {
                h.write_u8(2);
                h.write_u16(kind);
            }
            Self::Named(kind, sym) => {
                h.write_u8(3);
                h.write_u16(kind);
                h.write_u32(sym.0);
            }
        }
    }
}

/// Pre-computed algebraic & structural effect summary of a user macro or user environment.
///
/// Computed once at `\def` / `\newcommand` / `\let` / `\newenvironment` definition time so
/// `evaluate_dirty_algebra` classifies dirty slices containing macro calls (`\lp`, `\amp`,
/// `\def\a{\over}`, `\def\x#1\stop{...}`) in $O(1)$ without expanding macro bodies!
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MacroShapeSummary {
    /// Net unbalanced closing delimiters emitted by the macro body before opening ones.
    pub(crate) unbalanced_closes: Arc<[GroupOpenTag]>,
    /// Net unbalanced opening delimiters left open by the macro body (`\newcommand{\lp}{\left(}`).
    pub(crate) unbalanced_opens: Arc<[GroupOpenTag]>,
    /// True if the macro body itself contains crossed delimiters (`{\endgroup}`).
    pub(crate) crossed_dyck: bool,
    /// Depth-0 barriers emitted by the macro body (`&`, `\\`, `\middle`, `\of`, `\over`).
    pub(crate) barriers: BarrierMask,
    /// Parameter count (`0..=9`).
    pub(crate) arity: u8,
    /// True if `#1` has an optional `[default]` bracket lookahead (`PEEKED_AHEAD`).
    pub(crate) has_opt_arg: bool,
    /// True if defined via delimited `\def\x#1\stop{...}` template (`DELIMITED_ARGS`).
    pub(crate) has_delimited_params: bool,
    /// 64-bit bloom mask of literal delimiter token hashes in delimited `\def` patterns.
    pub(crate) delimiter_bloom: u64,
    /// True if the expansion body executes `\def`, `\gdef`, `\let`, `\definecolor`, `\require`, etc.
    pub(crate) mutates_env: bool,
    /// True if the expansion body accesses `GroupExtState` / `RowExtState` (`bussproofs`, `\tag`).
    pub(crate) mutates_container_state: bool,
}

impl MacroShapeSummary {
    #[inline]
    pub(crate) fn is_impure(&self) -> bool {
        self.crossed_dyck
            || !self.unbalanced_closes.is_empty()
            || !self.unbalanced_opens.is_empty()
            || !self.barriers.is_empty()
            || self.has_delimited_params
            || self.mutates_env
            || self.mutates_container_state
    }

    #[inline]
    pub(crate) fn token_bloom_bit(token_text: &str) -> u64 {
        let mut h = ParseHasher128::new(0x4445_4C49_4D5F_424C);
        h.write_bytes(token_text.as_bytes());
        let bit = (h.finish() as u64) & 63;
        1u64 << bit
    }
}

/// Lexical scope identifier within a `SymbolTable` (`0` = formula root scope).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct ScopeId(pub(crate) u32);

/// Definition index within [`SymbolTable::defs`].
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct DefId(pub(crate) u32);

/// Reference index within [`SymbolTable::refs`].
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct RefId(pub(crate) u32);

/// Recorded lexical symbol definition (`\newcommand{\foo}`, `\label{eq:1}`, `\definecolor{c}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DefRecord {
    pub(crate) id: DefId,
    pub(crate) namespace: NamespaceId,
    pub(crate) symbol: SymbolId,
    pub(crate) name_span: TextSpan,
    pub(crate) decl_span: TextSpan,
    pub(crate) scope: ScopeId,
    pub(crate) parent_scope: Option<ScopeId>,
    pub(crate) is_global: bool,
    pub(crate) preview: Arc<str>,
}

/// Recorded symbol usage / reference site (`\foo`, `\ref{eq:1}`, `\eqref{eq:1}`, `\color{c}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RefRecord {
    pub(crate) id: RefId,
    pub(crate) namespace: NamespaceId,
    pub(crate) symbol: SymbolId,
    pub(crate) span: TextSpan,
    pub(crate) scope: ScopeId,
    pub(crate) target_def: Option<DefId>,
}

/// Recorded macro or environment expansion step for LSP hover inspection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExpansionRecord {
    pub(crate) call_span: TextSpan,
    pub(crate) def_id: Option<DefId>,
    pub(crate) depth: u16,
    pub(crate) one_step: Arc<str>,
}

/// Target definition reference inside a chunk-relative [`RelSymbolDelta`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelDefTarget {
    None,
    /// Targets the `k`-th `DefRecord` emitted inside the same cached chunk (`0..defs.len()`).
    ChunkLocal(u32),
    /// Resolves against the active `BindingEnv` (`(ns, sym_key)`) at cache-replay entry time so shifted
    /// `DefId`s and compacted interners never go stale (`Claude #4874302324`)!
    EnvLookup(NamespaceId, SymKey),
    /// Invariant external `DefId` inherited from `env_in`.
    External(DefId),
}

/// Chunk-relative lexical scope reference inside [`RelSymbolDelta`] (`Claude #4874302301`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelScope {
    Root,
    EnclosingCurrent,
    /// `k`-th lexical scope opened within the cached leaf chunk (`0..chunk.summary.scopes_opened`).
    ChunkLocal(u32),
}

impl RelScope {
    pub(crate) fn encode_def(
        sid: ScopeId,
        is_global: bool,
        leaf_scope_id0: u32,
        enclosing_cur: ScopeId,
    ) -> Self {
        if is_global {
            Self::Root
        } else {
            Self::encode_ref(sid, leaf_scope_id0, enclosing_cur)
        }
    }

    pub(crate) fn encode_ref(sid: ScopeId, leaf_scope_id0: u32, enclosing_cur: ScopeId) -> Self {
        if sid.0 >= leaf_scope_id0 {
            Self::ChunkLocal(sid.0 - leaf_scope_id0)
        } else if sid == enclosing_cur {
            Self::EnclosingCurrent
        } else {
            Self::Root
        }
    }

    pub(crate) fn decode(self, replay_scope_id0: u32, enclosing_cur: ScopeId) -> ScopeId {
        match self {
            Self::Root => ScopeId(0),
            Self::EnclosingCurrent => enclosing_cur,
            Self::ChunkLocal(off) => ScopeId(replay_scope_id0.saturating_add(off)),
        }
    }
}

/// Chunk-relative parent lexical scope reference on [`RelDefEntry`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum RelParentScope {
    /// Definition recorded at chunk depth 0 (`parent_scope == enclosing_parent`).
    EnclosingParent,
    /// Definition recorded at chunk depth 1 (`parent_scope == Some(enclosing_cur)`).
    EnclosingCurrent,
    /// Definition recorded at chunk depth >= 2 (`parent_scope == Some(ScopeId(replay_scope_id0 + off))`).
    ChunkLocal(u32),
}

impl RelParentScope {
    pub(crate) fn encode(
        parent_scope: Option<ScopeId>,
        leaf_scope_id0: u32,
        enclosing_cur: ScopeId,
    ) -> Self {
        match parent_scope {
            Some(sid) if sid.0 >= leaf_scope_id0 => Self::ChunkLocal(sid.0 - leaf_scope_id0),
            Some(sid) if sid == enclosing_cur => Self::EnclosingCurrent,
            _ => Self::EnclosingParent,
        }
    }

    pub(crate) fn decode(
        self,
        replay_scope_id0: u32,
        enclosing_cur: ScopeId,
        enclosing_parent: Option<ScopeId>,
    ) -> Option<ScopeId> {
        match self {
            Self::EnclosingParent => enclosing_parent,
            Self::EnclosingCurrent => Some(enclosing_cur),
            Self::ChunkLocal(off) => Some(ScopeId(replay_scope_id0.saturating_add(off))),
        }
    }
}

/// Chunk-relative symbol definition record inside [`RelSymbolDelta`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelDefEntry {
    pub(crate) namespace: NamespaceId,
    pub(crate) symbol: SymKey,
    pub(crate) name_span: RelSpan,
    pub(crate) decl_span: RelSpan,
    pub(crate) rel_scope: RelScope,
    pub(crate) rel_parent_scope: RelParentScope,
    pub(crate) is_global: bool,
    pub(crate) preview: Arc<str>,
    pub(crate) survives_at_exit: bool,
}

/// Chunk-relative symbol reference record inside [`RelSymbolDelta`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelRefEntry {
    pub(crate) namespace: NamespaceId,
    pub(crate) symbol: SymKey,
    pub(crate) span: RelSpan,
    pub(crate) rel_scope: RelScope,
    pub(crate) target: RelDefTarget,
}

/// Chunk-relative macro expansion record inside [`RelSymbolDelta`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelExpansionEntry {
    pub(crate) call_span: RelSpan,
    pub(crate) target: RelDefTarget,
    pub(crate) depth: u16,
    pub(crate) one_step: Arc<str>,
}

/// Container-relative symbol table delta cached inside `ParseCache` entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RelSymbolDelta {
    pub(crate) defs: Vec<RelDefEntry>,
    pub(crate) refs: Vec<RelRefEntry>,
    pub(crate) expansions: Vec<RelExpansionEntry>,
}

impl RelSymbolDelta {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.defs.is_empty() && self.refs.is_empty() && self.expansions.is_empty()
    }
}

/// Complete lexical symbol table attached to `ParsedFormula` (`Sink::Full`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SymbolTable {
    pub(crate) defs: Vec<DefRecord>,
    pub(crate) refs: Vec<RefRecord>,
    pub(crate) expansions: Vec<ExpansionRecord>,
}

impl SymbolTable {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.defs.is_empty() && self.refs.is_empty() && self.expansions.is_empty()
    }

    /// Merges retained left (`< left_byte_len`), newly parsed `mid` (already at absolute offsets and
    /// starting at `1 + left_scopes`), and shifted right (`>= prev_right_start`, shifted by `byte_delta`
    /// and `right_scope_delta`) symbol records while remapping `DefId`s and `RefId`s (`Codex #4872117233`,
    /// `Claude #4874302301`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn splice_window(
        prev: &Self,
        prev_env: &super::core::BindingEnv,
        mid: &Self,
        next_env: &mut super::core::BindingEnv,
        left_byte_len: u32,
        prev_right_start: u32,
        has_right: bool,
        byte_delta: i64,
        right_scope_delta: i64,
    ) -> Self {
        let mut out = Self::new();
        let prev_def_count = prev.defs.len();
        let mut prev_def_remap: HashMap<DefId, DefId> = HashMap::new();
        let mut mid_def_remap: HashMap<DefId, DefId> = HashMap::new();

        let shift_span = |sp: TextSpan| -> TextSpan {
            TextSpan::new(((sp.start as i64) + byte_delta).max(0) as u32, sp.len)
        };
        let shift_right_scope = |sid: ScopeId| -> ScopeId {
            if sid == ScopeId(0) {
                ScopeId(0)
            } else {
                ScopeId(((sid.0 as i64) + right_scope_delta).max(1) as u32)
            }
        };

        // 1. Definitions: left + mid + shifted right
        if left_byte_len > 0 {
            for d in &prev.defs {
                if d.decl_span.end() <= left_byte_len {
                    let new_id = DefId(out.defs.len() as u32);
                    prev_def_remap.insert(d.id, new_id);
                    let mut c = d.clone();
                    c.id = new_id;
                    c.symbol = next_env.intern_sym_key(&prev_env.sym_key(d.symbol));
                    out.defs.push(c);
                }
            }
        }
        for d in &mid.defs {
            let new_id = DefId(out.defs.len() as u32);
            mid_def_remap.insert(d.id, new_id);
            let mut c = d.clone();
            c.id = new_id;
            out.defs.push(c);
        }
        if has_right {
            for d in &prev.defs {
                if d.decl_span.start >= prev_right_start {
                    let new_id = DefId(out.defs.len() as u32);
                    prev_def_remap.insert(d.id, new_id);
                    let mut c = d.clone();
                    c.id = new_id;
                    c.symbol = next_env.intern_sym_key(&prev_env.sym_key(d.symbol));
                    c.name_span = shift_span(c.name_span);
                    c.decl_span = shift_span(c.decl_span);
                    c.scope = shift_right_scope(c.scope);
                    c.parent_scope = c.parent_scope.map(shift_right_scope);
                    out.defs.push(c);
                }
            }
        }

        let remap_prev_target = |target: Option<DefId>| -> Option<DefId> {
            let id = target?;
            if let Some(&mapped) = prev_def_remap.get(&id) {
                Some(mapped)
            } else if (id.0 as usize) >= prev_def_count {
                // External `DefId` inherited from `env_in` (not an index into `prev.defs`).
                Some(id)
            } else {
                None
            }
        };
        let remap_mid_target = |target: Option<DefId>| -> Option<DefId> {
            let id = target?;
            if let Some(&mapped) = mid_def_remap.get(&id) {
                Some(mapped)
            } else if (id.0 as usize) >= mid.defs.len() {
                Some(id)
            } else {
                None
            }
        };

        // 2. References: left + mid + shifted right
        if left_byte_len > 0 {
            for r in &prev.refs {
                if r.span.end() <= left_byte_len {
                    let new_id = RefId(out.refs.len() as u32);
                    let mapped_sym = next_env.intern_sym_key(&prev_env.sym_key(r.symbol));
                    out.refs.push(RefRecord {
                        id: new_id,
                        symbol: mapped_sym,
                        target_def: remap_prev_target(r.target_def),
                        ..*r
                    });
                }
            }
        }
        for r in &mid.refs {
            let new_id = RefId(out.refs.len() as u32);
            out.refs.push(RefRecord {
                id: new_id,
                target_def: remap_mid_target(r.target_def),
                ..*r
            });
        }
        if has_right {
            for r in &prev.refs {
                if r.span.start >= prev_right_start {
                    let new_id = RefId(out.refs.len() as u32);
                    let mapped_sym = next_env.intern_sym_key(&prev_env.sym_key(r.symbol));
                    out.refs.push(RefRecord {
                        id: new_id,
                        symbol: mapped_sym,
                        span: shift_span(r.span),
                        scope: shift_right_scope(r.scope),
                        target_def: remap_prev_target(r.target_def),
                        ..*r
                    });
                }
            }
        }

        // 3. Expansions: left + mid + shifted right
        if left_byte_len > 0 {
            for ex in &prev.expansions {
                if ex.call_span.end() <= left_byte_len {
                    let mut c = ex.clone();
                    c.def_id = remap_prev_target(c.def_id);
                    out.expansions.push(c);
                }
            }
        }
        for ex in &mid.expansions {
            let mut c = ex.clone();
            c.def_id = remap_mid_target(c.def_id);
            out.expansions.push(c);
        }
        if has_right {
            for ex in &prev.expansions {
                if ex.call_span.start >= prev_right_start {
                    let mut c = ex.clone();
                    c.call_span = shift_span(c.call_span);
                    c.def_id = remap_prev_target(c.def_id);
                    out.expansions.push(c);
                }
            }
        }

        out
    }

    /// Finds the definition or reference covering `byte_offset` and resolves its target [`DefRecord`].
    ///
    /// Prefers strict half-open containment `[start, end)` before inclusive right-edge fallback
    /// `[start, end]` so adjacent tokens (`\let\a=\alpha\a\a`) resolve cleanly at token boundaries!
    pub(crate) fn definition_at(&self, byte_offset: u32) -> Option<&DefRecord> {
        let strict = |sp: TextSpan| byte_offset >= sp.start && byte_offset < sp.end();
        if let Some(r) = self.refs.iter().find(|r| strict(r.span)) {
            return r.target_def.and_then(|d| self.defs.get(d.0 as usize));
        }
        if let Some(d) = self.defs.iter().find(|d| strict(d.name_span)) {
            return Some(d);
        }
        if let Some(r) = self
            .refs
            .iter()
            .find(|r| r.target_def.is_some() && r.span.contains_offset(byte_offset))
        {
            return r.target_def.and_then(|d| self.defs.get(d.0 as usize));
        }
        self.defs
            .iter()
            .find(|d| d.name_span.contains_offset(byte_offset))
    }

    /// Returns all reference sites bound to `def_id` (lexical shadowing-exact!).
    pub(crate) fn references_to(&self, def_id: DefId) -> impl Iterator<Item = &RefRecord> {
        self.refs
            .iter()
            .filter(move |r| r.target_def == Some(def_id))
    }
}
