//! TeX 7-namespace symbol interning, macro algebraic summaries, and lexical `SymbolTable`
//! powering go-to-definition, find-references, safe scoped rename, and hover expansion traces.

use std::collections::HashMap;
use std::sync::Arc;

use super::element::BarrierMask;
use super::notice::{ParseHasher128, RelSpan, TextSpan};

/// Distinct TeX symbol namespace (`\foo` vs `\begin{foo}` vs `\label{foo}` vs `\color{foo}`).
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
    pub(crate) const COUNT: usize = 7;
}

/// Instance-scoped interned symbol identifier (zero process-global interner state).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct SymbolId(pub(crate) u32);

/// CoW-friendly instance-owned string interner for TeX control sequences, environment names,
/// labels, colors, tag forms, counters, and package names.
#[derive(Clone, Debug, Default)]
pub(crate) struct SymbolInterner {
    to_id: HashMap<Arc<str>, SymbolId>,
    strings: Vec<Arc<str>>,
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
        let id = SymbolId(self.strings.len() as u32);
        let arc: Arc<str> = Arc::from(text);
        self.strings.push(Arc::clone(&arc));
        self.to_id.insert(arc, id);
        id
    }

    #[inline]
    pub(crate) fn lookup(&self, text: &str) -> Option<SymbolId> {
        self.to_id.get(text).copied()
    }

    #[inline]
    pub(crate) fn resolve(&self, id: SymbolId) -> &str {
        self.strings.get(id.0 as usize).map_or("", |s| s.as_ref())
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.strings.len()
    }
}

/// Typed delimiter opener classification used in [`MacroShapeSummary`] and `DyckSummary`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum GroupOpenTag {
    #[default]
    Brace,
    BeginGroup,
    LeftRight,
    Env(SymbolId),
}

impl GroupOpenTag {
    #[inline]
    pub(crate) fn write_hash(self, h: &mut ParseHasher128) {
        match self {
            Self::Brace => h.write_u8(1),
            Self::BeginGroup => h.write_u8(2),
            Self::LeftRight => h.write_u8(3),
            Self::Env(sym) => {
                h.write_u8(4);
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

/// Container-relative symbol table delta cached inside `ParseCache` entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RelSymbolDelta {
    pub(crate) defs: Vec<(NamespaceId, SymbolId, RelSpan, RelSpan, bool, Arc<str>)>,
    pub(crate) refs: Vec<(NamespaceId, SymbolId, RelSpan)>,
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

    /// Finds the definition or reference covering `byte_offset` and resolves its target [`DefRecord`].
    pub(crate) fn definition_at(&self, byte_offset: u32) -> Option<&DefRecord> {
        if let Some(r) = self
            .refs
            .iter()
            .find(|r| r.span.contains_offset(byte_offset))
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
