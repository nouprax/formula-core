//! Concrete `Host<'a, 's>` hook facade & container extension-state contracts (`§3.2`).
//!
//! Compile-time Zero-Leak Boundary (`§7.1 #1`):
//! - [`Host`] itself is defined inside `crate::parse::core` with `pub(in crate::parse::core)`
//!   fields and re-exported here, so syntax elements under `crate::parse::elements` can invoke
//!   [`Host`]'s safe hook methods with **100% static dispatch** (`0` `dyn` vtables) while being
//!   statically prevented by `rustc` from touching `Host`'s internal state or `parse::core::*`.

use std::any::Any;
use std::sync::Arc;

use super::core::{
    BindingValue, LexAtomView, NodeMarker, OpaqueScanMatch, OpaqueScanRule, ProvenanceBuf,
    SpliceFrame,
};
use crate::parse::element::BarrierMask;
use crate::parse::notice::{RelSpan, TextSpan};
use crate::parse::symbol::{DefId, GroupOpenTag, NamespaceId, SymbolId};
use crate::semantic::SemanticItem;

#[allow(unused_imports)]
pub(crate) use super::core::{DyckSummary, Host, ScopeStyle, SubBufferCloser};

/// Typed per-group accumulator state owned by Core's `GroupFrame` (`bussproofs` `ProofGroupState`,
/// `colortbl` cell state, etc.). Accessing via `host.group_state_mut::<T>()` automatically marks
/// the active chunk `NodeFlags::HAS_CONTAINER_STATE`.
pub(crate) trait GroupExtState: Any + Default + std::fmt::Debug + 'static {}
impl<T: Any + Default + std::fmt::Debug + 'static> GroupExtState for T {}

/// Typed per-row accumulator state owned by Core's active grid `RowFrame` (`RowTagSpec`, `\rowcolor`, `\shoveleft`).
pub(crate) trait RowExtState: Any + Default + std::fmt::Debug + 'static {}
impl<T: Any + Default + std::fmt::Debug + 'static> RowExtState for T {}

/// Math-list atom entry carried on `GroupFrame`, tracking whether an open prime run (`x'` -> `x'^2`)
/// can still coalesce with a directly following `^` before an intervening `ScopeSwitch` or `_` closes it!
#[derive(Clone, Debug)]
pub(crate) struct AtomEntry {
    pub(crate) item: SemanticItem,
    pub(crate) prime_sup_open: Option<SemanticItem>,
}

impl AtomEntry {
    #[inline]
    pub(crate) const fn plain(item: SemanticItem) -> Self {
        Self {
            item,
            prime_sup_open: None,
        }
    }
}

/// Element-supplied diagnostic callbacks for paired delimiter recovery (`§3.2`, zero syntax in `parse::core`).
#[derive(Copy, Clone)]
pub(crate) struct DelimiterDiagnostics {
    pub(crate) on_missing_closer: fn(&mut Host<'_, '_>, GroupOpenTag, RelSpan),
    pub(crate) on_stray_close_brace: fn(&mut Host<'_, '_>, GroupOpenTag, RelSpan),
    pub(crate) on_named_mismatch: Option<fn(&mut Host<'_, '_>, SymbolId, &str, RelSpan)>,
}

impl std::fmt::Debug for DelimiterDiagnostics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DelimiterDiagnostics")
            .field("has_named_mismatch", &self.on_named_mismatch.is_some())
            .finish()
    }
}

/// Declarative stop condition passed by an `Element` callback to `host.parse_group_until(...)`.
#[derive(Copy, Clone, Debug)]
pub(crate) enum StopCond {
    /// Parse to end of formula / buffer (`Root`).
    Eof,
    /// Parse until matching closing delimiter.
    ClosingTag {
        tag: GroupOpenTag,
        diag: DelimiterDiagnostics,
    },
    /// Parse until matching closing delimiter, leaving an unmatched `}` unconsumed for an enclosing `{...}` scope.
    ClosingTagLeaveBrace {
        tag: GroupOpenTag,
        diag: DelimiterDiagnostics,
    },
    /// Parse until matching closing delimiter OR any depth-0 barrier in `barriers`.
    ClosingOrBarrier {
        closing: Option<(GroupOpenTag, DelimiterDiagnostics)>,
        barriers: BarrierMask,
    },
}

/// Outcome explaining why `host.parse_group_until(...)` stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StopOutcome {
    Eof,
    Closed(RelSpan),
    Barrier {
        mask: BarrierMask,
        span: RelSpan,
        cs_name: Arc<str>,
    },
    UnclosedRecovered {
        expected: GroupOpenTag,
        at_rel: u32,
    },
}

/// Optional `[...]` bracket slice returned by `host.parse_opt_bracket(...)`.
#[derive(Clone, Debug)]
pub(crate) struct BracketSlice {
    pub(crate) full_span: RelSpan,
    pub(crate) inner_span: RelSpan,
    pub(crate) items: Vec<SemanticItem>,
    pub(crate) closed: bool,
}

/// Result of `host.resolve_symbol(ns, sym, span)` (`§3.2`).
#[derive(Clone, Debug)]
pub(crate) struct SymbolLookup {
    pub(crate) value: Option<BindingValue>,
    pub(crate) def_id: Option<DefId>,
}

/// Declaration payload passed to `host.define_symbol(...)` (`§3.2`).
#[derive(Clone, Debug)]
pub(crate) struct BindingDecl {
    pub(crate) namespace: NamespaceId,
    pub(crate) symbol: SymbolId,
    pub(crate) value: BindingValue,
    pub(crate) name_span: RelSpan,
    pub(crate) decl_span: RelSpan,
    pub(crate) is_global: bool,
    pub(crate) preview: Arc<str>,
}

/// Re-exports of cursor & scan helpers usable by `parse::elements::*` without importing `parse::core::*`.
pub(crate) type HostAtomView<'a> = LexAtomView<'a>;
pub(crate) type HostOpaqueMatch = OpaqueScanMatch;
pub(crate) type HostOpaqueRule = OpaqueScanRule;
pub(crate) type HostNodeMarker = NodeMarker;
pub(crate) type HostSpliceFrame = SpliceFrame;
pub(crate) type HostProvenanceBuf = ProvenanceBuf;
pub(crate) type HostTextSpan = TextSpan;
