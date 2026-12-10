//! CoW 7-namespace `BindingEnv`, monotonic `(owner_id, EnvEpoch)`, `PrioritizedPkgOrder`,
//! `CompactReadSet` (positive & negative probe tracking), and `ChunkEnvDelta` replay (`§3.3, §5.3`).
//!
//! Zero process-global state (`INV-8`): `owner_id` and `EnvEpoch` are issued by the
//! owning `ParseCache` / `Session` / `Document` instance.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ir::PaintToken;
use crate::parse::core::cursor::VirtualAtom;
use crate::parse::element::{ElementId, PkgId, PkgMask};
use crate::parse::notice::ParseHasher128;
use crate::parse::symbol::{DefId, MacroShapeSummary, NamespaceId, SymbolId, SymbolInterner};

/// Monotonic environment mutation epoch within a `Session`, `Document`, or `ParseCache`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct EnvEpoch(pub(crate) u64);

/// Parameter delimiter token in a delimited `\def\x#1\stop#2{...}` template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MacroBodyPiece {
    Atom(VirtualAtom),
    /// `#1`..`#9` (`param_idx` is `0..9`).
    Param(u8),
}

/// User-defined control sequence (`\def`, `\gdef`, `\edef`, `\xdef`, `\newcommand`, `\let`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UserControlSeqDef {
    pub(crate) name_sym: SymbolId,
    pub(crate) def_id: Option<DefId>,
    /// True for `\let\foo=\undefined` tombstones (stops Tier-3 package fallback immediately!).
    pub(crate) is_undefined_tombstone: bool,
    /// Present for `\let\alias=\builtin_primitive` (`Tier-1` frozen builtin binding).
    pub(crate) frozen_element: Option<ElementId>,
    pub(crate) arity: u8,
    pub(crate) opt_default: Option<Arc<[VirtualAtom]>>,
    /// Literal delimiter texts following each parameter in delimited `\def` (`len == arity` when delimited).
    pub(crate) param_delimiters: Option<Arc<[Arc<str>]>>,
    pub(crate) body: Arc<[MacroBodyPiece]>,
    pub(crate) shape: MacroShapeSummary,
    pub(crate) witness_hash128: u128,
}

impl UserControlSeqDef {
    pub(crate) fn compute_witness(
        name_sym: SymbolId,
        tombstone: bool,
        frozen: Option<ElementId>,
        arity: u8,
        has_opt: bool,
        body: &[MacroBodyPiece],
    ) -> u128 {
        let mut h = ParseHasher128::new(0x5553_4552_4353_4446);
        h.write_u32(name_sym.0);
        h.write_u8(u8::from(tombstone));
        h.write_u16(frozen.map_or(u16::MAX, |e| e.0));
        h.write_u8(arity);
        h.write_u8(u8::from(has_opt));
        h.write_u32(body.len() as u32);
        for p in body {
            match p {
                MacroBodyPiece::Atom(va) => {
                    h.write_u8(1);
                    h.write_u8(va.kind as u8);
                    h.write_bytes(va.text.as_str().as_bytes());
                    h.write_u16(va.frozen_elem.map_or(u16::MAX, |e| e.0));
                }
                MacroBodyPiece::Param(idx) => {
                    h.write_u8(2);
                    h.write_u8(*idx);
                }
            }
        }
        h.finish()
    }
}

/// User-defined environment (`\newenvironment`, `\renewenvironment`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UserEnvDef {
    pub(crate) name_sym: SymbolId,
    pub(crate) def_id: Option<DefId>,
    pub(crate) arity: u8,
    pub(crate) opt_default: Option<Arc<[VirtualAtom]>>,
    pub(crate) begin_body: Arc<[MacroBodyPiece]>,
    pub(crate) end_body: Arc<[VirtualAtom]>,
    pub(crate) shape: MacroShapeSummary,
    pub(crate) witness_hash128: u128,
}

/// User-defined named color (`\definecolor{name}{model}{spec}`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ColorBinding {
    pub(crate) sym: SymbolId,
    pub(crate) paint: PaintToken,
    pub(crate) def_id: Option<DefId>,
}

/// User-defined equation tag format (`\newtagform{name}[inner]{open}{close}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagFormBinding {
    pub(crate) sym: SymbolId,
    pub(crate) open: Arc<str>,
    pub(crate) close: Arc<str>,
    pub(crate) inner_cmd: Option<Arc<str>>,
    pub(crate) def_id: Option<DefId>,
    pub(crate) witness_hash128: u128,
}

/// Exported equation label binding (`\label{eq:foo}` -> formatted number/tag string).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LabelBinding {
    pub(crate) sym: SymbolId,
    pub(crate) tag_text: Arc<str>,
    pub(crate) def_id: Option<DefId>,
    pub(crate) witness_hash128: u128,
}

/// Typed value stored in [`BindingEnv`] across all 7 TeX namespaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BindingValue {
    ControlSeq(Arc<UserControlSeqDef>),
    Environment(Arc<UserEnvDef>),
    Label(Arc<LabelBinding>),
    Color(ColorBinding),
    TagForm(Arc<TagFormBinding>),
    Counter(i32),
    PackageActive(PkgId),
}

impl BindingValue {
    #[inline]
    pub(crate) fn def_id(&self) -> Option<DefId> {
        match self {
            Self::ControlSeq(c) => c.def_id,
            Self::Environment(e) => e.def_id,
            Self::Label(l) => l.def_id,
            Self::Color(c) => c.def_id,
            Self::TagForm(t) => t.def_id,
            Self::Counter(_) | Self::PackageActive(_) => None,
        }
    }

    pub(crate) fn with_def_id(&self, new_def_id: Option<DefId>) -> Self {
        match self {
            Self::ControlSeq(c) => {
                if c.def_id == new_def_id {
                    return Self::ControlSeq(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.def_id = new_def_id;
                Self::ControlSeq(Arc::new(cloned))
            }
            Self::Environment(e) => {
                if e.def_id == new_def_id {
                    return Self::Environment(Arc::clone(e));
                }
                let mut cloned = (**e).clone();
                cloned.def_id = new_def_id;
                Self::Environment(Arc::new(cloned))
            }
            Self::Label(l) => {
                if l.def_id == new_def_id {
                    return Self::Label(Arc::clone(l));
                }
                let mut cloned = (**l).clone();
                cloned.def_id = new_def_id;
                Self::Label(Arc::new(cloned))
            }
            Self::Color(c) => {
                let mut copy = *c;
                copy.def_id = new_def_id;
                Self::Color(copy)
            }
            Self::TagForm(t) => {
                if t.def_id == new_def_id {
                    return Self::TagForm(Arc::clone(t));
                }
                let mut cloned = (**t).clone();
                cloned.def_id = new_def_id;
                Self::TagForm(Arc::new(cloned))
            }
            Self::Counter(v) => Self::Counter(*v),
            Self::PackageActive(p) => Self::PackageActive(*p),
        }
    }

    #[inline]
    pub(crate) fn witness_hash128(&self) -> u128 {
        match self {
            Self::ControlSeq(c) => c.witness_hash128,
            Self::Environment(e) => e.witness_hash128,
            Self::Label(l) => l.witness_hash128,
            Self::Color(c) => {
                let mut h = ParseHasher128::new(0x434F_4C4F_525F_5754);
                h.write_u32(c.sym.0);
                h.write_bytes(format!("{:?}", c.paint).as_bytes());
                h.finish()
            }
            Self::TagForm(t) => t.witness_hash128,
            Self::Counter(v) => {
                let mut h = ParseHasher128::new(0x434E_5452_5F57_5431);
                h.write_u32(*v as u32);
                h.finish()
            }
            Self::PackageActive(p) => {
                let mut h = ParseHasher128::new(0x504B_475F_5754_3031);
                h.write_u8(p.0);
                h.finish()
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NsSlot {
    val: BindingValue,
    global_gen: u64,
}

/// Undo entry pushed onto the active TeX group save-stack for local assignments (`tex.web` §283 `unsave`).
///
/// Uses `saved_global_gen` so global assignments (`\gdef`) supersede older local entries in **$O(1)$**
/// without scanning or compacting `undo_log` (`Codex #4872117203`, `Claude #4872754457`)!
#[derive(Clone, Debug)]
struct LocalUndoEntry {
    ns: NamespaceId,
    sym: SymbolId,
    prev: Option<NsSlot>,
    saved_global_gen: u64,
}

/// Environment mutations recorded during a cached chunk/subtree parse (`§5.3` `EnvDelta` replay!).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnvDeltaMap {
    pub(crate) entries: Vec<(NamespaceId, SymbolId, Option<BindingValue>)>,
    pub(crate) activated_pkgs: Vec<PkgId>,
    pub(crate) active_tag_form: Option<Option<SymbolId>>,
}

impl EnvDeltaMap {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.activated_pkgs.is_empty() && self.active_tag_form.is_none()
    }

    #[inline]
    pub(crate) fn contains(&self, ns: NamespaceId, sym: SymbolId) -> bool {
        self.entries.iter().any(|(n, s, _)| *n == ns && *s == sym)
    }

    pub(crate) fn record_binding(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        val: Option<BindingValue>,
    ) {
        if let Some(slot) = self
            .entries
            .iter_mut()
            .find(|(n, s, _)| *n == ns && *s == sym)
        {
            slot.2 = val;
        } else {
            self.entries.push((ns, sym, val));
        }
    }

    pub(crate) fn merge_from(&mut self, other: &Self) {
        for (ns, sym, val) in &other.entries {
            self.record_binding(*ns, *sym, val.clone());
        }
        for &pkg in &other.activated_pkgs {
            if !self.activated_pkgs.contains(&pkg) {
                self.activated_pkgs.push(pkg);
            }
        }
        if let Some(tf) = other.active_tag_form {
            self.active_tag_form = Some(tf);
        }
    }
}

/// Combined local-group and global environment delta attached to a `ParseCache` entry (§5.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChunkEnvDelta {
    /// Local assignments (`\def`, `\newcommand`, `\let`) surviving into downstream siblings of the same group.
    pub(crate) local_delta: EnvDeltaMap,
    /// Global assignments (`\gdef`, `\xdef`, `\global\def`, `\definecolor`, `\require`, `autoload`).
    pub(crate) global_delta: EnvDeltaMap,
}

impl ChunkEnvDelta {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.local_delta.is_empty() && self.global_delta.is_empty()
    }
}

/// Witness of a single `(NamespaceId, SymbolId)` probe in [`CompactReadSet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProbeWitness {
    /// Symbol was unbound (`None`) when probed (negative probe!).
    Absent,
    /// Symbol was bound to a value with exact payload + `witness_hash128` (CoW `Arc::ptr_eq` fast path!).
    Present(BindingValue),
}

/// Positive + negative dependency read-set validating `ParseCache` hits when `EnvEpoch` advanced (§5.3).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CompactReadSet {
    probes: Vec<(NamespaceId, SymbolId, ProbeWitness)>,
    required_active_pkgs: PkgMask,
    forbid_active_pkgs: PkgMask,
}

impl CompactReadSet {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Records the *initial* environment state observed before any chunk-local write to `(ns, sym)`.
    pub(crate) fn record_probe(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        val: Option<&BindingValue>,
    ) {
        if self.probes.iter().any(|(n, s, _)| *n == ns && *s == sym) {
            return;
        }
        let witness = match val {
            None => ProbeWitness::Absent,
            Some(v) => ProbeWitness::Present(v.clone()),
        };
        self.probes.push((ns, sym, witness));
    }

    #[inline]
    pub(crate) fn record_pkg_requirement(
        &mut self,
        active: PkgMask,
        autoload_checked_inactive: PkgMask,
    ) {
        self.required_active_pkgs = self.required_active_pkgs.union(active);
        self.forbid_active_pkgs = self.forbid_active_pkgs.union(autoload_checked_inactive);
    }

    pub(crate) fn merge_from_child(&mut self, child: &Self, local_writes: &EnvDeltaMap) {
        self.required_active_pkgs = self.required_active_pkgs.union(child.required_active_pkgs);
        self.forbid_active_pkgs = self.forbid_active_pkgs.union(child.forbid_active_pkgs);
        for (ns, sym, wit) in &child.probes {
            // Do not hoist probes of symbols already written earlier inside this chunk!
            let written_earlier = local_writes
                .entries
                .iter()
                .any(|(wn, ws, _)| wn == ns && ws == sym);
            if !written_earlier && !self.probes.iter().any(|(n, s, _)| n == ns && s == sym) {
                self.probes.push((*ns, *sym, wit.clone()));
            }
        }
    }

    /// Verifies exact equality of every probed binding against `env` using `Arc::ptr_eq` fast paths!
    pub(crate) fn matches_exact(&self, env: &BindingEnv) -> bool {
        if (env.active_pkgs.0 & self.required_active_pkgs.0) != self.required_active_pkgs.0 {
            return false;
        }
        if (env.active_pkgs.0 & self.forbid_active_pkgs.0) != 0 {
            return false;
        }
        for (ns, sym, expected) in &self.probes {
            let current = env.get_raw(*ns, *sym);
            match (expected, current) {
                (ProbeWitness::Absent, None) => {}
                (ProbeWitness::Present(exp), Some(cur)) => {
                    if !binding_values_fast_eq(exp, cur) {
                        return false;
                    }
                }
                _ => return false,
            }
        }
        true
    }

    #[inline]
    pub(crate) fn intersects_changed_symbols(&self, changed: &[(NamespaceId, SymbolId)]) -> bool {
        self.probes
            .iter()
            .any(|(ns, sym, _)| changed.contains(&(*ns, *sym)))
    }
}

fn virtual_atom_sem_eq(a: &VirtualAtom, b: &VirtualAtom) -> bool {
    a.kind == b.kind
        && a.text == b.text
        && a.frozen_elem == b.frozen_elem
        && a.alias_sym == b.alias_sym
}

fn virtual_atom_slice_sem_eq(a: &[VirtualAtom], b: &[VirtualAtom]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| virtual_atom_sem_eq(x, y))
}

fn opt_virtual_atoms_sem_eq(
    a: &Option<Arc<[VirtualAtom]>>,
    b: &Option<Arc<[VirtualAtom]>>,
) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(sa), Some(sb)) => Arc::ptr_eq(sa, sb) || virtual_atom_slice_sem_eq(sa, sb),
        _ => false,
    }
}

fn macro_body_sem_eq(a: &[MacroBodyPiece], b: &[MacroBodyPiece]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|(pa, pb)| match (pa, pb) {
            (MacroBodyPiece::Atom(va), MacroBodyPiece::Atom(vb)) => virtual_atom_sem_eq(va, vb),
            (MacroBodyPiece::Param(ia), MacroBodyPiece::Param(ib)) => ia == ib,
            _ => false,
        })
}

fn binding_values_fast_eq(a: &BindingValue, b: &BindingValue) -> bool {
    match (a, b) {
        (BindingValue::ControlSeq(ca), BindingValue::ControlSeq(cb)) => {
            Arc::ptr_eq(ca, cb)
                || (ca.witness_hash128 == cb.witness_hash128
                    && ca.name_sym == cb.name_sym
                    && ca.is_undefined_tombstone == cb.is_undefined_tombstone
                    && ca.frozen_element == cb.frozen_element
                    && ca.arity == cb.arity
                    && opt_virtual_atoms_sem_eq(&ca.opt_default, &cb.opt_default)
                    && ca.param_delimiters == cb.param_delimiters
                    && (Arc::ptr_eq(&ca.body, &cb.body) || macro_body_sem_eq(&ca.body, &cb.body))
                    && ca.shape == cb.shape)
        }
        (BindingValue::Environment(ea), BindingValue::Environment(eb)) => {
            Arc::ptr_eq(ea, eb)
                || (ea.witness_hash128 == eb.witness_hash128
                    && ea.name_sym == eb.name_sym
                    && ea.arity == eb.arity
                    && opt_virtual_atoms_sem_eq(&ea.opt_default, &eb.opt_default)
                    && (Arc::ptr_eq(&ea.begin_body, &eb.begin_body)
                        || macro_body_sem_eq(&ea.begin_body, &eb.begin_body))
                    && (Arc::ptr_eq(&ea.end_body, &eb.end_body)
                        || virtual_atom_slice_sem_eq(&ea.end_body, &eb.end_body))
                    && ea.shape == eb.shape)
        }
        (BindingValue::Label(la), BindingValue::Label(lb)) => {
            Arc::ptr_eq(la, lb)
                || (la.witness_hash128 == lb.witness_hash128
                    && la.sym == lb.sym
                    && la.tag_text == lb.tag_text)
        }
        (BindingValue::Color(ca), BindingValue::Color(cb)) => {
            ca.sym == cb.sym && ca.paint == cb.paint
        }
        (BindingValue::TagForm(ta), BindingValue::TagForm(tb)) => {
            Arc::ptr_eq(ta, tb)
                || (ta.witness_hash128 == tb.witness_hash128
                    && ta.sym == tb.sym
                    && ta.open == tb.open
                    && ta.close == tb.close
                    && ta.inner_cmd == tb.inner_cmd)
        }
        (BindingValue::Counter(va), BindingValue::Counter(vb)) => va == vb,
        (BindingValue::PackageActive(pa), BindingValue::PackageActive(pb)) => pa == pb,
        _ => false,
    }
}

type NamespaceMaps = [Arc<HashMap<SymbolId, NsSlot>>; NamespaceId::COUNT];

/// Unified CoW 7-namespace TeX / MathJax binding environment (`INV-3`, `INV-8`).
#[derive(Clone, Debug)]
pub(crate) struct BindingEnv {
    pub(crate) owner_id: u64,
    pub(crate) epoch: EnvEpoch,
    /// Shared monotonic epoch allocator across all `.clone()` snapshots of this environment
    /// lineage (`Codex #4872117209`, zero process-global atomics `INV-8`).
    epoch_alloc: Arc<AtomicU64>,
    next_global_gen: u64,
    /// Shared across `.clone()` snapshots of this environment lineage so `SymbolId`s stored in
    /// `ParseCache` (`CompactReadSet`, `ChunkEnvDelta`, `RelSymbolDelta`) never alias across edits!
    interner: Arc<std::sync::RwLock<SymbolInterner>>,
    namespaces: NamespaceMaps,
    active_pkgs: PkgMask,
    autoload_pkgs: PkgMask,
    /// Priority-ordered package list: host-added extra packages (`ADDED_PRIORITY = -1`) precede
    /// default packages (`DEFAULT_PRIORITY = 5`), and dynamically `\require`d / `autoload`ed
    /// packages append at the end (`§3.3`).
    pkg_order: Arc<Vec<PkgId>>,
    /// $O(1)$ priority rank table (`0..64` when active, `u16::MAX` when inactive) so multi-package
    /// trigger overrides resolve in $O(1)$ without linear scanning `pkg_order` (`Claude #4872751346`).
    pkg_ranks: [u16; 64],
    active_tag_form: Option<SymbolId>,
    /// Formula-local TeX group save-stack (`{...}`, `\left..\middle..\right`, `\begin..\end`).
    undo_frames: Vec<usize>,
    undo_log: Vec<LocalUndoEntry>,
    /// Persistent MathJax `begingroup` snapshots surviving across formulas (`Claude #4872751335`).
    begingroup_stack: Vec<NamespaceMaps>,
    begingroup_sandbox_base: usize,
    global_since_begingroup: Vec<(NamespaceId, SymbolId, Option<NsSlot>)>,
}

impl Default for BindingEnv {
    fn default() -> Self {
        Self::new(1)
    }
}

impl BindingEnv {
    pub(crate) fn new(owner_id: u64) -> Self {
        let mut pkg_ranks = [u16::MAX; 64];
        pkg_ranks[PkgId::BASE.0 as usize] = 0;
        Self {
            owner_id,
            epoch: EnvEpoch(1),
            epoch_alloc: Arc::new(AtomicU64::new(2)),
            next_global_gen: 0,
            interner: Arc::new(std::sync::RwLock::new(SymbolInterner::new())),
            namespaces: std::array::from_fn(|_| Arc::new(HashMap::new())),
            active_pkgs: PkgMask::BASE_ONLY,
            autoload_pkgs: PkgMask::EMPTY,
            pkg_order: Arc::new(vec![PkgId::BASE]),
            pkg_ranks,
            active_tag_form: None,
            undo_frames: Vec::new(),
            undo_log: Vec::new(),
            begingroup_stack: Vec::new(),
            begingroup_sandbox_base: 0,
            global_since_begingroup: Vec::new(),
        }
    }

    pub(crate) fn with_packages(
        owner_id: u64,
        default_pkgs: &[(PkgId, i16)],
        host_extra_pkgs: &[PkgId],
        autoload_pkgs: PkgMask,
    ) -> Self {
        let mut env = Self::new(owner_id);
        env.autoload_pkgs = autoload_pkgs;
        let mut entries: Vec<(i16, usize, PkgId)> = Vec::new();
        let mut active = PkgMask::EMPTY;
        for (ord, &pkg) in host_extra_pkgs.iter().enumerate() {
            active.insert(pkg);
            entries.push((-1, ord, pkg));
        }
        let offset = host_extra_pkgs.len();
        for (ord, &(pkg, prio)) in default_pkgs.iter().enumerate() {
            active.insert(pkg);
            if !entries.iter().any(|(_, _, p)| *p == pkg) {
                entries.push((prio, offset + ord, pkg));
            }
        }
        entries.sort_by_key(|&(prio, ord, _)| (prio, ord));
        let ordered: Vec<PkgId> = entries.into_iter().map(|(_, _, p)| p).collect();
        let mut ranks = [u16::MAX; 64];
        for (idx, &pkg) in ordered.iter().enumerate() {
            if (pkg.0 as usize) < 64 {
                ranks[pkg.0 as usize] = idx as u16;
            }
        }
        env.active_pkgs = active;
        env.pkg_order = Arc::new(ordered);
        env.pkg_ranks = ranks;
        env
    }

    #[inline]
    pub(crate) fn lineage_id(&self) -> usize {
        Arc::as_ptr(&self.epoch_alloc) as usize
    }

    #[inline]
    fn bump_epoch(&mut self) {
        self.epoch = EnvEpoch(self.epoch_alloc.fetch_add(1, Ordering::Relaxed));
    }

    #[inline]
    pub(crate) fn active_pkgs(&self) -> PkgMask {
        self.active_pkgs
    }

    #[inline]
    pub(crate) fn autoload_pkgs(&self) -> PkgMask {
        self.autoload_pkgs
    }

    #[inline]
    pub(crate) fn pkg_order(&self) -> &[PkgId] {
        &self.pkg_order
    }

    #[inline]
    pub(crate) fn pkg_ranks(&self) -> &[u16; 64] {
        &self.pkg_ranks
    }

    #[inline]
    pub(crate) fn active_tag_form(&self) -> Option<SymbolId> {
        self.active_tag_form
    }

    /// Structural semantic comparison of persistent environment state for differential testing.
    #[cfg(test)]
    pub(crate) fn semantically_eq(&self, other: &Self) -> bool {
        if self.active_pkgs != other.active_pkgs
            || self.pkg_order != other.pkg_order
            || self.active_tag_form != other.active_tag_form
            || self.begingroup_stack.len() != other.begingroup_stack.len()
            || self.begingroup_sandbox_base != other.begingroup_sandbox_base
        {
            return false;
        }
        for ns_idx in 0..NamespaceId::COUNT {
            let ma = &self.namespaces[ns_idx];
            let mb = &other.namespaces[ns_idx];
            if ma.len() != mb.len() {
                return false;
            }
            for (&sym_a, slot_a) in ma.iter() {
                let name = self.resolve_symbol_arc(sym_a);
                let Some(sym_b) = other.lookup_symbol(&name) else {
                    return false;
                };
                let Some(slot_b) = mb.get(&sym_b) else {
                    return false;
                };
                if !binding_values_fast_eq(&slot_a.val, &slot_b.val) {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn intern_symbol(&self, text: &str) -> SymbolId {
        if let Some(id) = self
            .interner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .lookup(text)
        {
            return id;
        }
        self.interner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .intern(text)
    }

    #[inline]
    pub(crate) fn lookup_symbol(&self, text: &str) -> Option<SymbolId> {
        self.interner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .lookup(text)
    }

    #[inline]
    pub(crate) fn resolve_symbol_arc(&self, id: SymbolId) -> Arc<str> {
        self.interner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .resolve_arc(id)
    }

    #[inline]
    pub(crate) fn get_raw(&self, ns: NamespaceId, sym: SymbolId) -> Option<&BindingValue> {
        self.namespaces
            .get(ns.0 as usize)
            .and_then(|m| m.get(&sym))
            .map(|s| &s.val)
    }

    #[inline]
    pub(crate) fn current_def_id(&self, ns: NamespaceId, sym: SymbolId) -> Option<DefId> {
        self.get_raw(ns, sym).and_then(BindingValue::def_id)
    }

    pub(crate) fn rebind_def_id(&mut self, ns: NamespaceId, sym: SymbolId, new_def_id: DefId) {
        if let Some(cur_slot) = self.namespaces[ns.0 as usize].get(&sym) {
            if cur_slot.val.def_id() == Some(new_def_id) {
                return;
            }
            let next_slot = NsSlot {
                val: cur_slot.val.with_def_id(Some(new_def_id)),
                global_gen: cur_slot.global_gen,
            };
            Arc::make_mut(&mut self.namespaces[ns.0 as usize]).insert(sym, next_slot);
        }
    }

    /// Read-only unrecorded peek used by `evaluate_dirty_algebra` (`dyck.rs`).
    pub(crate) fn peek_control_seq_unrecorded(
        &self,
        cs_name: &str,
    ) -> Option<&Arc<UserControlSeqDef>> {
        let sym = self.lookup_symbol(cs_name)?;
        match self.get_raw(NamespaceId::CONTROL_SEQ, sym)? {
            BindingValue::ControlSeq(def) => Some(def),
            _ => None,
        }
    }

    pub(crate) fn peek_env_by_id_unrecorded(&self, sym: SymbolId) -> Option<&Arc<UserEnvDef>> {
        match self.get_raw(NamespaceId::ENVIRONMENT, sym)? {
            BindingValue::Environment(def) => Some(def),
            _ => None,
        }
    }

    /// Probes `(ns, sym)` and records BOTH positive and negative hits into `read_set` (`INV-3`),
    /// skipping symbols already written locally earlier in the active scope!
    pub(crate) fn probe(
        &self,
        ns: NamespaceId,
        sym: SymbolId,
        read_set: &mut CompactReadSet,
        local_writes: &EnvDeltaMap,
    ) -> Option<&BindingValue> {
        let val = self.get_raw(ns, sym);
        if !local_writes.contains(ns, sym) {
            read_set.record_probe(ns, sym, val);
        }
        val
    }

    /// Enters a new formula-local TeX save-stack frame (`{...}`, `\left`, `\middle` `push_math`).
    pub(crate) fn push_group(&mut self) {
        self.undo_frames.push(self.undo_log.len());
    }

    /// Pops the current formula-local TeX save-stack frame (`unsave` at `}`, `\middle`, `\right`)
    /// in **$O(1)$ per local assignment**, skipping entries superseded by a newer `global_gen`!
    pub(crate) fn pop_group(&mut self) {
        let Some(mark) = self.undo_frames.pop() else {
            return;
        };
        if self.undo_log.len() == mark {
            return;
        }
        let mut mutated = false;
        while self.undo_log.len() > mark {
            let entry = self.undo_log.pop().unwrap();
            let cur_gen = self.namespaces[entry.ns.0 as usize]
                .get(&entry.sym)
                .map_or(0, |s| s.global_gen);
            if cur_gen > entry.saved_global_gen {
                // `tex.web` §283: global assignment occurred after this local save entry; keep global!
                continue;
            }
            mutated = true;
            let map = Arc::make_mut(&mut self.namespaces[entry.ns.0 as usize]);
            match entry.prev {
                Some(slot) => {
                    map.insert(entry.sym, slot);
                }
                None => {
                    map.remove(&entry.sym);
                }
            }
        }
        if mutated {
            self.bump_epoch();
        }
    }

    /// Pushes a persistent MathJax `\begingroup` snapshot (`suite.tsv:1120-1154`, `Claude #4872751335`).
    /// Unclosed `\begingroup` frames persist across formulas without error.
    pub(crate) fn push_begingroup(&mut self) {
        self.begingroup_stack.push(self.namespaces.clone());
        self.bump_epoch();
    }

    /// Pops a persistent MathJax `\endgroup` snapshot, returning `false` when no frame is open
    /// above `begingroup_sandbox_base` (so the `\endgroup` element emits `MissingBegingroup`).
    pub(crate) fn pop_endgroup(&mut self) -> bool {
        if self.begingroup_stack.len() <= self.begingroup_sandbox_base {
            return false;
        }
        let mut restored = self.begingroup_stack.pop().unwrap();
        self.apply_global_overrides_onto(&mut restored);
        self.namespaces = restored;
        if self.begingroup_stack.is_empty() {
            self.global_since_begingroup.clear();
        }
        self.bump_epoch();
        true
    }

    /// Implements MathJax `\begingroupReset` (`pkg_catalog.rs:4395`).
    pub(crate) fn begingroup_reset(&mut self) {
        if self.begingroup_stack.len() <= self.begingroup_sandbox_base {
            return;
        }
        let mut restored = self.begingroup_stack[self.begingroup_sandbox_base].clone();
        self.begingroup_stack.truncate(self.begingroup_sandbox_base);
        self.apply_global_overrides_onto(&mut restored);
        self.namespaces = restored;
        if self.begingroup_stack.is_empty() {
            self.global_since_begingroup.clear();
        }
        self.bump_epoch();
    }

    /// Implements MathJax `\begingroupSandbox` (`pkg_catalog.rs:4400`).
    pub(crate) fn begingroup_sandbox(&mut self) {
        if !self.begingroup_stack.is_empty() {
            let mut base = self.begingroup_stack[0].clone();
            self.apply_global_overrides_onto(&mut base);
            self.namespaces = base;
            self.begingroup_stack.clear();
            self.global_since_begingroup.clear();
        }
        self.begingroup_stack.push(self.namespaces.clone());
        self.begingroup_sandbox_base = self.begingroup_stack.len();
        self.bump_epoch();
    }

    fn apply_global_overrides_onto(&self, target: &mut NamespaceMaps) {
        for (ns, sym, slot_opt) in &self.global_since_begingroup {
            let map = &target[ns.0 as usize];
            let saved_gen = map.get(sym).map_or(0, |s| s.global_gen);
            match slot_opt {
                Some(g_slot) if g_slot.global_gen > saved_gen => {
                    Arc::make_mut(&mut target[ns.0 as usize]).insert(*sym, g_slot.clone());
                }
                None => {
                    Arc::make_mut(&mut target[ns.0 as usize]).remove(sym);
                }
                _ => {}
            }
        }
    }

    /// Writes a local or global binding into `(ns, sym)` in **$O(1)$** and updates `delta` (`§5.3`).
    pub(crate) fn set_binding(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        val: BindingValue,
        is_global: bool,
        delta: &mut ChunkEnvDelta,
    ) {
        if is_global {
            self.next_global_gen += 1;
            let g = self.next_global_gen;
            let new_slot = NsSlot {
                val: val.clone(),
                global_gen: g,
            };
            Arc::make_mut(&mut self.namespaces[ns.0 as usize]).insert(sym, new_slot.clone());
            if !self.begingroup_stack.is_empty() {
                self.global_since_begingroup.push((ns, sym, Some(new_slot)));
            }
            delta
                .global_delta
                .record_binding(ns, sym, Some(val.clone()));
            delta.local_delta.record_binding(ns, sym, Some(val));
        } else {
            let map = Arc::make_mut(&mut self.namespaces[ns.0 as usize]);
            let saved_gen = map.get(&sym).map_or(0, |s| s.global_gen);
            let prev = map.insert(
                sym,
                NsSlot {
                    val: val.clone(),
                    global_gen: saved_gen,
                },
            );
            if !self.undo_frames.is_empty() {
                self.undo_log.push(LocalUndoEntry {
                    ns,
                    sym,
                    prev,
                    saved_global_gen: saved_gen,
                });
            }
            delta.local_delta.record_binding(ns, sym, Some(val));
        }
        self.bump_epoch();
    }

    /// Dynamically activates `pkg` in-formula (`\require{pkg}` or `autoload`), appending it after
    /// already-active packages without usurping earlier active package bindings (`§3.3` Tier 3/4).
    pub(crate) fn activate_package_dynamic(&mut self, pkg: PkgId, delta: &mut ChunkEnvDelta) {
        if self.active_pkgs.contains(pkg) {
            return;
        }
        self.active_pkgs.insert(pkg);
        if !self.pkg_order.contains(&pkg) {
            let rank = self.pkg_order.len() as u16;
            Arc::make_mut(&mut self.pkg_order).push(pkg);
            if (pkg.0 as usize) < 64 {
                self.pkg_ranks[pkg.0 as usize] = rank;
            }
        }
        if !delta.global_delta.activated_pkgs.contains(&pkg) {
            delta.global_delta.activated_pkgs.push(pkg);
        }
        self.bump_epoch();
    }

    /// Replays a cached [`ChunkEnvDelta`] on a `ParseCache` hit (`Codex #4870410590`) in $O(|\Delta|)$!
    pub(crate) fn replay_chunk_delta(&mut self, delta: &ChunkEnvDelta) {
        if delta.is_empty() {
            return;
        }
        for &(ns, sym, ref val_opt) in &delta.global_delta.entries {
            self.next_global_gen += 1;
            let g = self.next_global_gen;
            let map = Arc::make_mut(&mut self.namespaces[ns.0 as usize]);
            match val_opt {
                Some(v) => {
                    let slot = NsSlot {
                        val: v.clone(),
                        global_gen: g,
                    };
                    map.insert(sym, slot.clone());
                    if !self.begingroup_stack.is_empty() {
                        self.global_since_begingroup.push((ns, sym, Some(slot)));
                    }
                }
                None => {
                    map.remove(&sym);
                    if !self.begingroup_stack.is_empty() {
                        self.global_since_begingroup.push((ns, sym, None));
                    }
                }
            }
        }
        for &pkg in &delta.global_delta.activated_pkgs {
            if !self.active_pkgs.contains(pkg) {
                self.active_pkgs.insert(pkg);
                if !self.pkg_order.contains(&pkg) {
                    let rank = self.pkg_order.len() as u16;
                    Arc::make_mut(&mut self.pkg_order).push(pkg);
                    if (pkg.0 as usize) < 64 {
                        self.pkg_ranks[pkg.0 as usize] = rank;
                    }
                }
            }
        }
        if let Some(tf) = delta.global_delta.active_tag_form {
            self.active_tag_form = tf;
        }
        for &(ns, sym, ref val_opt) in &delta.local_delta.entries {
            let is_also_global = delta
                .global_delta
                .entries
                .iter()
                .any(|(gn, gs, _)| *gn == ns && *gs == sym);
            if is_also_global {
                continue;
            }
            let map = Arc::make_mut(&mut self.namespaces[ns.0 as usize]);
            let saved_gen = map.get(&sym).map_or(0, |s| s.global_gen);
            let prev = match val_opt {
                Some(v) => map.insert(
                    sym,
                    NsSlot {
                        val: v.clone(),
                        global_gen: saved_gen,
                    },
                ),
                None => map.remove(&sym),
            };
            if !self.undo_frames.is_empty() {
                self.undo_log.push(LocalUndoEntry {
                    ns,
                    sym,
                    prev,
                    saved_global_gen: saved_gen,
                });
            }
        }
        self.bump_epoch();
    }
}
