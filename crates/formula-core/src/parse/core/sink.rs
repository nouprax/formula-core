//! Unified concrete syntax, symbol-table, semantic-index, and diagnostic builder ([`FullBuilder`]).
//!
//! Architectural guarantee:
//! - There is **one** parse execution path and **one** concrete builder across all rendering,
//!   incremental editing, and LSP operations (`0` dual-sink branching, `0` `BatchSink`).
//! - Transactional sandboxed sub-evaluations on [`crate::parse::host::Host`] increment
//!   `sandbox_depth` on [`FullBuilder`] so virtual delimiter/reference sub-fragments never mutate
//!   the outer formula's green `SyntaxChunk` tree, `SymbolTable`, or `Notice` stream while still
//!   executing on the single live `Host`.

use std::sync::Arc;

use crate::parse::core::dyck::DyckSummary;
use crate::parse::core::env::BindingEnv;
use crate::parse::core::lexer::LexAtomKind;
use crate::parse::element::{BarrierMask, ElementId, LexMode, RoleTag, SemTokClass};
use crate::parse::notice::{
    ErrorId, Fix, Notice, NoticeLevel, NoticeSource, RelatedSpan, TextSpan,
};
use crate::parse::symbol::{
    DefId, DefRecord, ExpansionRecord, NamespaceId, RefId, RefRecord, ScopeId, SymbolId,
    SymbolTable,
};
use crate::parse::tree::{
    MAX_CHUNK_FANOUT, NodeFlags, NodeSemanticIndex, RowBoundarySummary, SyntaxChild, SyntaxChunk,
    SyntaxNode, SyntaxToken,
};
use crate::semantic::{SemanticItem, SemanticNode};

/// Active open node frame inside [`FullBuilder`].
#[derive(Debug)]
struct OpenSyntaxFrame {
    elem_id: ElementId,
    role: RoleTag,
    entry_mode: LexMode,
    flags: NodeFlags,
    finished_leaves: Vec<Arc<SyntaxChunk>>,
    cur_leaf_children: Vec<SyntaxChild>,
    cur_leaf_dyck: DyckSummary,
    cur_leaf_barriers: BarrierMask,
    cur_leaf_bloom: u64,
    cur_leaf_flags: NodeFlags,
    cur_leaf_direct_scopes_opened: u32,
    cur_leaf_expansions: u32,
    cur_leaf_peak_buf: Option<u32>,
}

impl OpenSyntaxFrame {
    fn new(elem_id: ElementId, role: RoleTag, entry_mode: LexMode, flags: NodeFlags) -> Self {
        Self {
            elem_id,
            role,
            entry_mode,
            flags,
            finished_leaves: Vec::new(),
            cur_leaf_children: Vec::new(),
            cur_leaf_dyck: DyckSummary::neutral(),
            cur_leaf_barriers: BarrierMask::NONE,
            cur_leaf_bloom: 0,
            cur_leaf_flags: NodeFlags::NONE,
            cur_leaf_direct_scopes_opened: 0,
            cur_leaf_expansions: 0,
            cur_leaf_peak_buf: None,
        }
    }

    fn flush_current_leaf(&mut self, sem_slice_for_boundary: &[SemanticItem]) {
        if self.cur_leaf_children.is_empty()
            && self.cur_leaf_direct_scopes_opened == 0
            && self.cur_leaf_expansions == 0
        {
            return;
        }
        let boundary = if sem_slice_for_boundary.is_empty() {
            RowBoundarySummary::IDENTITY
        } else {
            RowBoundarySummary::from_semantic_items(sem_slice_for_boundary)
        };
        let leaf = SyntaxChunk::from_leaf_children_exact(
            std::mem::take(&mut self.cur_leaf_children),
            std::mem::take(&mut self.cur_leaf_dyck),
            std::mem::replace(&mut self.cur_leaf_barriers, BarrierMask::NONE),
            std::mem::replace(&mut self.cur_leaf_bloom, 0),
            boundary,
            std::mem::replace(&mut self.cur_leaf_flags, NodeFlags::NONE),
            std::mem::replace(&mut self.cur_leaf_direct_scopes_opened, 0),
            std::mem::replace(&mut self.cur_leaf_expansions, 0),
            std::mem::take(&mut self.cur_leaf_peak_buf),
        );
        self.finished_leaves.push(leaf);
    }

    #[inline]
    fn record_splice_push(&mut self, unbounded_splice_total: Option<u32>) {
        self.cur_leaf_expansions = self.cur_leaf_expansions.saturating_add(1);
        if let Some(bytes) = unbounded_splice_total {
            self.cur_leaf_peak_buf = Some(self.cur_leaf_peak_buf.map_or(bytes, |p| p.max(bytes)));
        }
    }

    fn push_child(
        &mut self,
        child: SyntaxChild,
        dyck: &DyckSummary,
        barriers: BarrierMask,
        bloom: u64,
        flags: NodeFlags,
    ) {
        let child_len = child.byte_len();
        let child_exp = child.expansions();
        let shifted_prev = self.cur_leaf_peak_buf.map(|p| p.saturating_add(child_len));
        self.cur_leaf_expansions = self.cur_leaf_expansions.saturating_add(child_exp);
        self.cur_leaf_peak_buf = match (shifted_prev, child.peak_splice_buffer()) {
            (Some(l), Some(r)) => Some(l.max(r)),
            (Some(l), None) => Some(l),
            (None, Some(r)) => Some(r),
            (None, None) => None,
        };
        self.cur_leaf_dyck = self.cur_leaf_dyck.combine(dyck);
        self.cur_leaf_barriers = self.cur_leaf_barriers.union(barriers);
        self.cur_leaf_bloom |= bloom;
        self.cur_leaf_flags = self.cur_leaf_flags.union(flags);
        self.cur_leaf_children.push(child);
    }

    fn append_prebuilt_chunk(&mut self, chunk: Arc<SyntaxChunk>) {
        self.flush_current_leaf(&[]);
        self.finished_leaves.push(chunk);
    }

    fn finish(mut self, sem_items_for_tail: &[SemanticItem]) -> Arc<SyntaxNode> {
        self.flush_current_leaf(sem_items_for_tail);
        let chunks = SyntaxChunk::build_tree(self.finished_leaves);
        SyntaxNode::new(self.elem_id, self.role, self.entry_mode, self.flags, chunks)
    }
}

/// Opaque marker handle returned by `host.open_node(...)` and consumed by `host.close_node(...)`.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct NodeMarker(pub(in crate::parse::core) u32);

/// Unified green-tree, symbol-table, semantic-index, and multi-error builder carried directly by
/// [`crate::parse::host::Host`].
#[derive(Debug)]
pub(crate) struct FullBuilder {
    open_frames: Vec<OpenSyntaxFrame>,
    completed_root: Option<Arc<SyntaxNode>>,
    pub(crate) symbols: SymbolTable,
    scope_stack: Vec<ScopeId>,
    next_scope_id: u32,
    pub(crate) sem_index: NodeSemanticIndex,
    pub(crate) notices: Vec<Notice>,
    strict_seq: u32,
    pub(crate) env_at_first_error: Option<BindingEnv>,
    pub(crate) cst_rebuilt: u32,
    pub(crate) cst_reused: u32,
    sandbox_depth: u32,
    sandbox_first_error: Option<(ErrorId, String, u32)>,
}

impl Default for FullBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl FullBuilder {
    pub(crate) fn new() -> Self {
        Self {
            open_frames: Vec::with_capacity(32),
            completed_root: None,
            symbols: SymbolTable::new(),
            scope_stack: vec![ScopeId(0)],
            next_scope_id: 1,
            sem_index: NodeSemanticIndex::default(),
            notices: Vec::new(),
            strict_seq: 0,
            env_at_first_error: None,
            cst_rebuilt: 0,
            cst_reused: 0,
            sandbox_depth: 0,
            sandbox_first_error: None,
        }
    }

    #[inline]
    pub(crate) fn in_sandbox(&self) -> bool {
        self.sandbox_depth > 0
    }

    #[inline]
    pub(crate) fn enter_sandbox(&mut self) -> Option<(ErrorId, String, u32)> {
        self.sandbox_depth = self.sandbox_depth.saturating_add(1);
        self.sandbox_first_error.take()
    }

    #[inline]
    pub(crate) fn exit_sandbox(
        &mut self,
        prev_error: Option<(ErrorId, String, u32)>,
    ) -> Option<(ErrorId, String, u32)> {
        self.sandbox_depth = self.sandbox_depth.saturating_sub(1);
        std::mem::replace(&mut self.sandbox_first_error, prev_error)
    }

    #[inline]
    pub(crate) fn set_initial_next_scope_id(&mut self, next_id: u32) {
        self.next_scope_id = next_id.max(1);
    }

    #[inline]
    pub(crate) fn next_scope_id(&self) -> u32 {
        self.next_scope_id
    }

    #[inline]
    pub(crate) fn current_scope_id(&self) -> ScopeId {
        self.scope_stack.last().copied().unwrap_or(ScopeId(0))
    }

    #[inline]
    pub(crate) fn parent_scope_id(&self) -> Option<ScopeId> {
        (self.scope_stack.len() >= 2).then(|| self.scope_stack[self.scope_stack.len() - 2])
    }

    pub(crate) fn push_lexical_scope(&mut self) -> ScopeId {
        if self.sandbox_depth > 0 {
            return self.current_scope_id();
        }
        let id = ScopeId(self.next_scope_id);
        self.next_scope_id += 1;
        self.scope_stack.push(id);
        if let Some(top) = self.open_frames.last_mut() {
            top.cur_leaf_direct_scopes_opened = top.cur_leaf_direct_scopes_opened.saturating_add(1);
        }
        id
    }

    pub(crate) fn pop_lexical_scope(&mut self) {
        if self.sandbox_depth > 0 {
            return;
        }
        if self.scope_stack.len() > 1 {
            self.scope_stack.pop();
        }
    }

    #[inline]
    pub(crate) fn record_splice_push(&mut self, unbounded_splice_total: Option<u32>) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut() {
            top.record_splice_push(unbounded_splice_total);
        }
    }

    pub(crate) fn open_node(
        &mut self,
        elem_id: ElementId,
        role: RoleTag,
        entry_mode: LexMode,
        flags: NodeFlags,
    ) -> NodeMarker {
        if self.sandbox_depth > 0 {
            return NodeMarker(0);
        }
        let depth = self.open_frames.len() as u32;
        self.open_frames
            .push(OpenSyntaxFrame::new(elem_id, role, entry_mode, flags));
        NodeMarker(depth)
    }

    pub(crate) fn add_flags_to_active(&mut self, flags: NodeFlags) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut() {
            top.flags = top.flags.union(flags);
            top.cur_leaf_flags = top.cur_leaf_flags.union(flags);
        }
    }

    pub(crate) fn record_dyck_on_active(&mut self, dyck: &DyckSummary) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut() {
            top.cur_leaf_dyck = top.cur_leaf_dyck.combine(dyck);
        }
    }

    pub(crate) fn record_barrier_on_active(&mut self, barrier: BarrierMask) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut() {
            top.cur_leaf_barriers = top.cur_leaf_barriers.union(barrier);
        }
    }

    /// Clears `SCOPED_CONTAINER_FLAGS` on the closing nested container frame once its owned
    /// `GroupFrame` has been drained (`Codex #4870608962`, `Claude #4872751275`).
    pub(crate) fn clear_container_state_on_closing_frame(&mut self, marker: NodeMarker) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(frame) = self.open_frames.get_mut(marker.0 as usize) {
            frame.flags = frame.flags.without(NodeFlags::SCOPED_CONTAINER_FLAGS);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_token(
        &mut self,
        kind: LexAtomKind,
        role: RoleTag,
        sem_class: SemTokClass,
        text: &str,
        dyck: &DyckSummary,
        barriers: BarrierMask,
        bloom: u64,
        flags: NodeFlags,
    ) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut() {
            let tok = SyntaxToken::new(kind, role, sem_class, text);
            top.push_child(SyntaxChild::Token(tok), dyck, barriers, bloom, flags);
        }
    }

    pub(crate) fn append_reused_chunk(&mut self, chunk: Arc<SyntaxChunk>) {
        if self.sandbox_depth > 0 {
            return;
        }
        self.cst_reused = self
            .cst_reused
            .saturating_add(chunk.summary.child_count.max(1));
        self.next_scope_id = self
            .next_scope_id
            .saturating_add(chunk.summary.scopes_opened);
        if let Some(top) = self.open_frames.last_mut() {
            top.append_prebuilt_chunk(chunk);
        }
    }

    #[inline]
    pub(crate) fn open_frame_depth(&self) -> usize {
        self.open_frames.len()
    }

    #[inline]
    pub(crate) fn active_leaf_child_count(&self) -> usize {
        self.open_frames
            .last()
            .map_or(0, |top| top.cur_leaf_children.len())
    }

    /// Flushes the active leaf chunk if it has reached `MAX_CHUNK_FANOUT` (32 children), called
    /// ONLY at complete math/text item boundaries (after trailing `NucleusModifier`s and outside
    /// macro splices) so `SyntaxChunk` seams always align 1:1 with `SemanticItem` seams!
    pub(crate) fn maybe_flush_item_boundary(&mut self) {
        if self.sandbox_depth > 0 {
            return;
        }
        if let Some(top) = self.open_frames.last_mut()
            && top.cur_leaf_children.len() >= MAX_CHUNK_FANOUT
        {
            top.flush_current_leaf(&[]);
        }
    }

    pub(crate) fn flush_chunk_boundary(
        &mut self,
        sem_slice: &[SemanticItem],
    ) -> Option<Arc<SyntaxChunk>> {
        if self.sandbox_depth > 0 {
            return None;
        }
        let top = self.open_frames.last_mut()?;
        if top.cur_leaf_children.is_empty() {
            return None;
        }
        top.flush_current_leaf(sem_slice);
        top.finished_leaves.last().cloned()
    }

    pub(crate) fn close_node(
        &mut self,
        marker: NodeMarker,
        sem_node: Option<&Arc<SemanticNode>>,
        tail_sem_items: &[SemanticItem],
        clears_scoped_flags: bool,
    ) -> Option<Arc<SyntaxNode>> {
        if self.sandbox_depth > 0 {
            return None;
        }
        if self.open_frames.len() != (marker.0 as usize) + 1 {
            return None;
        }
        let frame = self.open_frames.pop()?;
        let mut built = frame.finish(tail_sem_items);
        if clears_scoped_flags && built.flags.intersects(NodeFlags::SCOPED_CONTAINER_FLAGS) {
            built = SyntaxNode::with_cleared_scoped_flags(&built);
        }
        self.cst_rebuilt = self.cst_rebuilt.saturating_add(1);
        if let Some(sem) = sem_node {
            self.sem_index.record(&built, Arc::clone(sem));
        }
        if let Some(parent) = self.open_frames.last_mut() {
            let is_isolating = built.flags.contains(NodeFlags::ISOLATING_CONTAINER);
            let child_flags = built.flags.without(NodeFlags::ISOLATING_CONTAINER);
            let child_barriers = if is_isolating {
                BarrierMask::NONE
            } else {
                built.chunks.summary.barriers_depth0
            };
            parent.push_child(
                SyntaxChild::Node(Arc::clone(&built)),
                &built.chunks.summary.dyck,
                child_barriers,
                built.chunks.summary.delimiter_bloom,
                child_flags,
            );
        } else {
            self.completed_root = Some(Arc::clone(&built));
        }
        Some(built)
    }

    #[inline]
    pub(crate) fn take_root(&mut self) -> Arc<SyntaxNode> {
        self.completed_root.take().unwrap_or_else(|| {
            SyntaxNode::new(
                ElementId::ROOT,
                RoleTag::ROOT,
                LexMode::Math,
                NodeFlags::ISOLATING_CONTAINER,
                SyntaxChunk::empty(),
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_symbol_def(
        &mut self,
        ns: NamespaceId,
        symbol: SymbolId,
        name_span: TextSpan,
        decl_span: TextSpan,
        is_global: bool,
        preview: Arc<str>,
    ) -> DefId {
        if self.sandbox_depth > 0 {
            return DefId(0);
        }
        let cur_scope = if is_global {
            ScopeId(0)
        } else {
            self.current_scope_id()
        };
        let parent_scope = self.parent_scope_id();
        self.record_symbol_def_with_scope(
            ns,
            symbol,
            name_span,
            decl_span,
            cur_scope,
            parent_scope,
            is_global,
            preview,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_symbol_def_with_scope(
        &mut self,
        ns: NamespaceId,
        symbol: SymbolId,
        name_span: TextSpan,
        decl_span: TextSpan,
        cur_scope: ScopeId,
        parent_scope: Option<ScopeId>,
        is_global: bool,
        preview: Arc<str>,
    ) -> DefId {
        if self.sandbox_depth > 0 {
            return DefId(0);
        }
        let id = DefId(self.symbols.defs.len() as u32);
        self.symbols.defs.push(DefRecord {
            id,
            namespace: ns,
            symbol,
            name_span,
            decl_span,
            scope: cur_scope,
            parent_scope,
            is_global,
            preview,
        });
        id
    }

    pub(crate) fn record_symbol_ref(
        &mut self,
        ns: NamespaceId,
        symbol: SymbolId,
        span: TextSpan,
        target_def: Option<DefId>,
    ) -> RefId {
        if self.sandbox_depth > 0 {
            return RefId(0);
        }
        let scope = self.current_scope_id();
        self.record_symbol_ref_with_scope(ns, symbol, span, scope, target_def)
    }

    pub(crate) fn record_symbol_ref_with_scope(
        &mut self,
        ns: NamespaceId,
        symbol: SymbolId,
        span: TextSpan,
        scope: ScopeId,
        target_def: Option<DefId>,
    ) -> RefId {
        if self.sandbox_depth > 0 {
            return RefId(0);
        }
        let id = RefId(self.symbols.refs.len() as u32);
        self.symbols.refs.push(RefRecord {
            id,
            namespace: ns,
            symbol,
            span,
            scope,
            target_def,
        });
        id
    }

    pub(crate) fn record_expansion(
        &mut self,
        call_span: TextSpan,
        def_id: Option<DefId>,
        depth: u16,
        one_step: Arc<str>,
    ) {
        if self.sandbox_depth > 0 {
            return;
        }
        self.symbols.expansions.push(ExpansionRecord {
            call_span,
            def_id,
            depth,
            one_step,
        });
    }

    pub(crate) fn emit_strict(
        &mut self,
        id: ErrorId,
        reason: String,
        span: TextSpan,
        strict_offset: u32,
        env_snapshot_fn: impl FnOnce() -> BindingEnv,
    ) {
        if self.sandbox_depth > 0 {
            if self.sandbox_first_error.is_none() {
                self.sandbox_first_error = Some((id, reason, strict_offset));
            }
            return;
        }
        let seq = self.strict_seq;
        self.strict_seq += 1;
        if seq == 0 && self.env_at_first_error.is_none() {
            self.env_at_first_error = Some(env_snapshot_fn());
        }
        self.add_flags_to_active(NodeFlags::HAS_NOTICE);
        self.notices.push(Notice {
            code: id.0,
            level: NoticeLevel::Error,
            reason,
            span,
            source: NoticeSource::Strict { seq, strict_offset },
            related: None,
            fixes: None,
        });
    }

    pub(crate) fn emit_recovery(
        &mut self,
        id: ErrorId,
        level: NoticeLevel,
        reason: String,
        span: TextSpan,
        related: Option<Arc<[RelatedSpan]>>,
        fixes: Option<Arc<[Fix]>>,
    ) {
        if self.sandbox_depth > 0 {
            return;
        }
        self.add_flags_to_active(NodeFlags::HAS_NOTICE);
        self.notices.push(Notice {
            code: id.0,
            level,
            reason,
            span,
            source: NoticeSource::Recover,
            related,
            fixes,
        });
    }
}
