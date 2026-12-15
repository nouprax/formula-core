//! Pure CoW value-type 10-namespace `BindingEnv` (`INV-3`, `INV-8`, `INV-9`: zero process-global
//! state, zero `RwLock`/`Mutex`/`Atomic*` interior mutability), $O(1)$ incremental 128-bit state
//! witness, `SymKey`-keyed `CompactReadSet` & `ChunkEnvDelta` replay, and bounded interner compaction
//! (`§3.3, §5.3`, `Claude #4874302324`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::ir::PaintToken;
use crate::options::{OptValue, OptionList};
use crate::parse::core::cache::{DEFAULT_MAX_BUFFER, DEFAULT_MAX_MACROS};
use crate::parse::core::cursor::VirtualAtom;
use crate::parse::core::lexer::AtomScanner;
use crate::parse::element::{ElementId, LexMode, PkgId, PkgMask};
use crate::parse::notice::{ParseHasher128, RelSpan};
use crate::parse::symbol::{
    DefId, MacroShapeSummary, NamespaceId, SymKey, SymbolId, SymbolInterner,
};
use crate::semantic::SemanticItem;

/// Tokenizes `src` under `mode` into provenance-carrying [`VirtualAtom`]s without exposing `AtomScanner`.
pub(crate) fn tokenize_virtual_atoms(src: &str, mode: LexMode, span: RelSpan) -> Vec<VirtualAtom> {
    let raw = AtomScanner::scan_str(src, mode);
    let mut out = Vec::with_capacity(raw.len());
    for a in raw {
        let s = a.rel_start as usize;
        let e = (a.rel_start + a.len) as usize;
        out.push(VirtualAtom::plain(a.kind, &src[s..e], span));
    }
    out
}

fn hash_opt_value(h: &mut ParseHasher128, val: &OptValue) {
    match val {
        OptValue::Null => h.write_u8(0),
        OptValue::Bool(b) => {
            h.write_u8(1);
            h.write_u8(u8::from(*b));
        }
        OptValue::Num(n) => {
            h.write_u8(2);
            h.write_u64(n.to_bits());
        }
        OptValue::Str(s) => {
            h.write_u8(3);
            h.write_bytes(s.as_bytes());
        }
        OptValue::List(list) => {
            h.write_u8(4);
            h.write_u32(list.len() as u32);
            for item in list.iter() {
                hash_opt_value(h, item);
            }
        }
        OptValue::Map(map) => {
            h.write_u8(5);
            h.write_u32(map.len() as u32);
            for (k, v) in map.iter() {
                h.write_bytes(k.as_bytes());
                hash_opt_value(h, v);
            }
        }
    }
}

fn compute_options_hash128(opts: &OptionList) -> u128 {
    if opts.is_empty() {
        return 0;
    }
    let mut h = ParseHasher128::new(0x4F50_545F_4C49_5354);
    h.write_u32(opts.len() as u32);
    for (k, v) in opts {
        h.write_bytes(k.as_bytes());
        hash_opt_value(&mut h, v);
    }
    h.finish()
}

/// Monotonic per-snapshot environment mutation counter (`INV-9`: pure value field).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct EnvEpoch(pub(crate) u64);

/// Replacement piece in a macro body (`\def`, `\newcommand`, `configmacros`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MacroBodyPiece {
    Atom(VirtualAtom),
    /// `#1`..`#9` (`param_idx` is `0..9`).
    Param(u8),
    /// Out-of-range or malformed `#x` parameter reference in a macro with `arity > 0`
    /// (checked at expansion time per MathJax `SubstituteArgs`).
    IllegalParam,
}

/// User-defined control sequence (`\def`, `\gdef`, `\edef`, `\xdef`, `\newcommand`, `\let`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UserControlSeqDef {
    pub(crate) name_sym: SymbolId,
    pub(crate) def_id: Option<DefId>,
    /// True for `\let\foo=\undefined` tombstones (stops Tier-3 package fallback immediately!).
    pub(crate) is_undefined_tombstone: bool,
    /// True for unexpandable control-sequence bindings created via alias assignment (e.g. `\let`
    /// to a built-in element, delimiter, implicit character token, or `\undefined`), as opposed
    /// to expandable user macros (`tex.web` `[210]`, `[473]`–`[478]`).
    pub(crate) is_unexpandable_token: bool,
    /// Present for `\let\alias=\builtin_primitive` (`Tier-1` frozen builtin binding).
    pub(crate) frozen_element: Option<ElementId>,
    pub(crate) arity: u8,
    pub(crate) opt_default: Option<Arc<[VirtualAtom]>>,
    /// Literal tokens required immediately after `\cs` before `#1` (or before body if `arity == 0`).
    pub(crate) leading_prefix: Option<Arc<str>>,
    /// Literal delimiter texts following each parameter in delimited `\def` (`len == arity` when delimited).
    pub(crate) param_delimiters: Option<Arc<[Arc<str>]>>,
    pub(crate) body: Arc<[MacroBodyPiece]>,
    pub(crate) shape: MacroShapeSummary,
    pub(crate) witness_hash128: u128,
}

fn hash_virtual_atoms(h: &mut ParseHasher128, atoms: &[VirtualAtom]) {
    h.write_u32(atoms.len() as u32);
    for va in atoms {
        h.write_u8(va.kind as u8);
        h.write_bytes(va.text.as_str().as_bytes());
        h.write_u16(va.frozen_elem.map_or(u16::MAX, |e| e.0));
        h.write_u8(u8::from(va.alias_sym.is_some()));
    }
}

fn hash_macro_body(h: &mut ParseHasher128, body: &[MacroBodyPiece]) {
    h.write_u32(body.len() as u32);
    for p in body {
        match p {
            MacroBodyPiece::Atom(va) => {
                h.write_u8(1);
                h.write_u8(va.kind as u8);
                h.write_bytes(va.text.as_str().as_bytes());
                h.write_u16(va.frozen_elem.map_or(u16::MAX, |e| e.0));
                h.write_u8(u8::from(va.alias_sym.is_some()));
            }
            MacroBodyPiece::Param(idx) => {
                h.write_u8(2);
                h.write_u8(*idx);
            }
            MacroBodyPiece::IllegalParam => {
                h.write_u8(3);
            }
        }
    }
}

impl UserControlSeqDef {
    /// Computes an interner-independent 128-bit witness hash from `name_str`, `opt_default`
    /// tokens, `param_delimiters` sequences, and `body` tokens (`Codex #4876095616`).
    pub(crate) fn compute_witness(
        name_str: &str,
        tombstone: bool,
        frozen: Option<ElementId>,
        arity: u8,
        opt_default: Option<&[VirtualAtom]>,
        param_delimiters: Option<&[Arc<str>]>,
        body: &[MacroBodyPiece],
    ) -> u128 {
        Self::compute_witness_full(
            name_str,
            tombstone,
            tombstone || frozen.is_some(),
            frozen,
            arity,
            opt_default,
            None,
            param_delimiters,
            body,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn compute_witness_ext(
        name_str: &str,
        tombstone: bool,
        frozen: Option<ElementId>,
        arity: u8,
        opt_default: Option<&[VirtualAtom]>,
        leading_prefix: Option<&str>,
        param_delimiters: Option<&[Arc<str>]>,
        body: &[MacroBodyPiece],
    ) -> u128 {
        Self::compute_witness_full(
            name_str,
            tombstone,
            tombstone || frozen.is_some(),
            frozen,
            arity,
            opt_default,
            leading_prefix,
            param_delimiters,
            body,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn compute_witness_full(
        name_str: &str,
        tombstone: bool,
        unexpandable_token: bool,
        frozen: Option<ElementId>,
        arity: u8,
        opt_default: Option<&[VirtualAtom]>,
        leading_prefix: Option<&str>,
        param_delimiters: Option<&[Arc<str>]>,
        body: &[MacroBodyPiece],
    ) -> u128 {
        let mut h = ParseHasher128::new(0x5553_4552_4353_4446);
        h.write_bytes(name_str.as_bytes());
        h.write_u8(u8::from(tombstone));
        h.write_u8(u8::from(unexpandable_token));
        h.write_u16(frozen.map_or(u16::MAX, |e| e.0));
        h.write_u8(arity);
        match opt_default {
            None => h.write_u8(0),
            Some(toks) => {
                h.write_u8(1);
                hash_virtual_atoms(&mut h, toks);
            }
        }
        match leading_prefix {
            None => h.write_u8(0),
            Some(pfx) => {
                h.write_u8(1);
                h.write_bytes(pfx.as_bytes());
            }
        }
        match param_delimiters {
            None => h.write_u8(0),
            Some(delims) => {
                h.write_u8(1);
                h.write_u32(delims.len() as u32);
                for d in delims {
                    h.write_bytes(d.as_bytes());
                }
            }
        }
        hash_macro_body(&mut h, body);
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

impl UserEnvDef {
    /// Computes an interner-independent 128-bit witness hash covering `opt_default`, `begin_body`, and `end_body`.
    pub(crate) fn compute_witness(
        name_str: &str,
        arity: u8,
        opt_default: Option<&[VirtualAtom]>,
        begin_body: &[MacroBodyPiece],
        end_body: &[VirtualAtom],
    ) -> u128 {
        let mut h = ParseHasher128::new(0x5553_4552_454E_5644);
        h.write_bytes(name_str.as_bytes());
        h.write_u8(arity);
        match opt_default {
            None => h.write_u8(0),
            Some(toks) => {
                h.write_u8(1);
                hash_virtual_atoms(&mut h, toks);
            }
        }
        hash_macro_body(&mut h, begin_body);
        hash_virtual_atoms(&mut h, end_body);
        h.finish()
    }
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
    pub(crate) open_item: Option<SemanticItem>,
    pub(crate) close: Arc<str>,
    pub(crate) close_item: Option<SemanticItem>,
    pub(crate) inner_cmd: Option<Arc<str>>,
    pub(crate) def_id: Option<DefId>,
    pub(crate) witness_hash128: u128,
}

/// Label-time `(NamespaceId, name, BindingValue)` snapshot captured at `\tag` / `\label` evaluation
/// time (`Claude #4922388710`: LaTeX `\protected@write` semantics).
pub(crate) type CapturedTagBindings = Arc<[(NamespaceId, Arc<str>, BindingValue)]>;

/// Exported equation label binding (`\label{eq:foo}` -> formatted number/tag string).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LabelBinding {
    pub(crate) sym: SymbolId,
    pub(crate) tag_text: Arc<str>,
    pub(crate) captured_bindings: CapturedTagBindings,
    pub(crate) def_id: Option<DefId>,
    pub(crate) witness_hash128: u128,
}

struct ParseStdHasher<'a>(&'a mut ParseHasher128);

impl Hasher for ParseStdHasher<'_> {
    #[inline]
    fn finish(&self) -> u64 {
        self.0.finish() as u64
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        self.0.write_bytes(bytes);
    }
}

/// Typed value stored in [`BindingEnv`] across all 10 namespaces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BindingValue {
    ControlSeq(Arc<UserControlSeqDef>),
    Environment(Arc<UserEnvDef>),
    Label(Arc<LabelBinding>),
    Color(ColorBinding),
    TagForm(Arc<TagFormBinding>),
    Counter(i32),
    PackageActive(PkgId),
    Delimiter(Option<char>),
    ColumnSpec { arity: u8, template: Arc<str> },
    ActiveChar(Arc<UserControlSeqDef>),
}

impl BindingValue {
    #[inline]
    pub(crate) fn def_id(&self) -> Option<DefId> {
        match self {
            Self::ControlSeq(c) | Self::ActiveChar(c) => c.def_id,
            Self::Environment(e) => e.def_id,
            Self::Label(l) => l.def_id,
            Self::Color(c) => c.def_id,
            Self::TagForm(t) => t.def_id,
            Self::Counter(_)
            | Self::PackageActive(_)
            | Self::Delimiter(_)
            | Self::ColumnSpec { .. } => None,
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
            Self::ActiveChar(c) => {
                if c.def_id == new_def_id {
                    return Self::ActiveChar(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.def_id = new_def_id;
                Self::ActiveChar(Arc::new(cloned))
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
            Self::Delimiter(d) => Self::Delimiter(*d),
            Self::ColumnSpec { arity, template } => Self::ColumnSpec {
                arity: *arity,
                template: Arc::clone(template),
            },
        }
    }

    /// Rebinds the primary `SymbolId` of this `BindingValue` when replaying a `SymKey`-keyed
    /// `ChunkEnvDelta` into an environment whose interner assigned a different `SymbolId`.
    pub(crate) fn with_primary_sym(&self, sym: SymbolId) -> Self {
        match self {
            Self::ControlSeq(c) => {
                if c.name_sym == sym {
                    return Self::ControlSeq(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.name_sym = sym;
                Self::ControlSeq(Arc::new(cloned))
            }
            Self::ActiveChar(c) => {
                if c.name_sym == sym {
                    return Self::ActiveChar(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.name_sym = sym;
                Self::ActiveChar(Arc::new(cloned))
            }
            Self::Environment(e) => {
                if e.name_sym == sym {
                    return Self::Environment(Arc::clone(e));
                }
                let mut cloned = (**e).clone();
                cloned.name_sym = sym;
                Self::Environment(Arc::new(cloned))
            }
            Self::Label(l) => {
                if l.sym == sym {
                    return Self::Label(Arc::clone(l));
                }
                let mut cloned = (**l).clone();
                cloned.sym = sym;
                Self::Label(Arc::new(cloned))
            }
            Self::Color(c) => {
                let mut copy = *c;
                copy.sym = sym;
                Self::Color(copy)
            }
            Self::TagForm(t) => {
                if t.sym == sym {
                    return Self::TagForm(Arc::clone(t));
                }
                let mut cloned = (**t).clone();
                cloned.sym = sym;
                Self::TagForm(Arc::new(cloned))
            }
            Self::Counter(v) => Self::Counter(*v),
            Self::PackageActive(p) => Self::PackageActive(*p),
            Self::Delimiter(d) => Self::Delimiter(*d),
            Self::ColumnSpec { arity, template } => Self::ColumnSpec {
                arity: *arity,
                template: Arc::clone(template),
            },
        }
    }

    /// Remaps all embedded `SymbolId`s (including `VirtualAtom::alias_sym`) during interner compaction.
    fn remap_all_symbols(
        &self,
        old_interner: &SymbolInterner,
        new_interner: &mut SymbolInterner,
    ) -> Self {
        let mut remap_sym =
            |s: SymbolId| -> SymbolId { new_interner.intern_sym_key(&old_interner.sym_key(s)) };
        let remap_va_slice = |slice: &[VirtualAtom],
                              old_int: &SymbolInterner,
                              new_int: &mut SymbolInterner|
         -> Option<Arc<[VirtualAtom]>> {
            if slice.iter().all(|va| va.alias_sym.is_none()) {
                return None;
            }
            let mapped: Vec<VirtualAtom> = slice
                .iter()
                .map(|va| VirtualAtom {
                    alias_sym: va
                        .alias_sym
                        .map(|s| new_int.intern_sym_key(&old_int.sym_key(s))),
                    ..va.clone()
                })
                .collect();
            Some(mapped.into())
        };
        let remap_pieces = |pieces: &[MacroBodyPiece],
                            old_int: &SymbolInterner,
                            new_int: &mut SymbolInterner|
         -> Option<Arc<[MacroBodyPiece]>> {
            let has_alias = pieces.iter().any(|p| match p {
                MacroBodyPiece::Atom(va) => va.alias_sym.is_some(),
                MacroBodyPiece::Param(_) | MacroBodyPiece::IllegalParam => false,
            });
            if !has_alias {
                return None;
            }
            let mapped: Vec<MacroBodyPiece> = pieces
                .iter()
                .map(|p| match p {
                    MacroBodyPiece::Atom(va) => MacroBodyPiece::Atom(VirtualAtom {
                        alias_sym: va
                            .alias_sym
                            .map(|s| new_int.intern_sym_key(&old_int.sym_key(s))),
                        ..va.clone()
                    }),
                    MacroBodyPiece::Param(idx) => MacroBodyPiece::Param(*idx),
                    MacroBodyPiece::IllegalParam => MacroBodyPiece::IllegalParam,
                })
                .collect();
            Some(mapped.into())
        };

        match self {
            Self::ControlSeq(c) => {
                let next_sym = remap_sym(c.name_sym);
                let next_opt = c
                    .opt_default
                    .as_ref()
                    .and_then(|s| remap_va_slice(s, old_interner, new_interner));
                let next_body = remap_pieces(&c.body, old_interner, new_interner);
                if next_sym == c.name_sym && next_opt.is_none() && next_body.is_none() {
                    return Self::ControlSeq(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.name_sym = next_sym;
                if let Some(o) = next_opt {
                    cloned.opt_default = Some(o);
                }
                if let Some(b) = next_body {
                    cloned.body = b;
                }
                Self::ControlSeq(Arc::new(cloned))
            }
            Self::ActiveChar(c) => {
                let next_sym = remap_sym(c.name_sym);
                let next_opt = c
                    .opt_default
                    .as_ref()
                    .and_then(|s| remap_va_slice(s, old_interner, new_interner));
                let next_body = remap_pieces(&c.body, old_interner, new_interner);
                if next_sym == c.name_sym && next_opt.is_none() && next_body.is_none() {
                    return Self::ActiveChar(Arc::clone(c));
                }
                let mut cloned = (**c).clone();
                cloned.name_sym = next_sym;
                if let Some(o) = next_opt {
                    cloned.opt_default = Some(o);
                }
                if let Some(b) = next_body {
                    cloned.body = b;
                }
                Self::ActiveChar(Arc::new(cloned))
            }
            Self::Environment(e) => {
                let next_sym = remap_sym(e.name_sym);
                let next_opt = e
                    .opt_default
                    .as_ref()
                    .and_then(|s| remap_va_slice(s, old_interner, new_interner));
                let next_begin = remap_pieces(&e.begin_body, old_interner, new_interner);
                let next_end = remap_va_slice(&e.end_body, old_interner, new_interner);
                if next_sym == e.name_sym
                    && next_opt.is_none()
                    && next_begin.is_none()
                    && next_end.is_none()
                {
                    return Self::Environment(Arc::clone(e));
                }
                let mut cloned = (**e).clone();
                cloned.name_sym = next_sym;
                if let Some(o) = next_opt {
                    cloned.opt_default = Some(o);
                }
                if let Some(b) = next_begin {
                    cloned.begin_body = b;
                }
                if let Some(en) = next_end {
                    cloned.end_body = en;
                }
                Self::Environment(Arc::new(cloned))
            }
            Self::Label(l) => {
                let next_sym = remap_sym(l.sym);
                let remapped_cap: Option<CapturedTagBindings> = if l.captured_bindings.is_empty() {
                    None
                } else {
                    Some(
                        l.captured_bindings
                            .iter()
                            .map(|(ns, name, val)| {
                                (
                                    *ns,
                                    Arc::clone(name),
                                    val.remap_all_symbols(old_interner, new_interner),
                                )
                            })
                            .collect::<Vec<_>>()
                            .into(),
                    )
                };
                if next_sym == l.sym && remapped_cap.is_none() {
                    Self::Label(Arc::clone(l))
                } else {
                    let mut cloned = (**l).clone();
                    cloned.sym = next_sym;
                    if let Some(cap) = remapped_cap {
                        cloned.captured_bindings = cap;
                    }
                    Self::Label(Arc::new(cloned))
                }
            }
            Self::Color(c) => {
                let mut copy = *c;
                copy.sym = remap_sym(c.sym);
                Self::Color(copy)
            }
            Self::TagForm(t) => {
                let next_sym = remap_sym(t.sym);
                if next_sym == t.sym {
                    Self::TagForm(Arc::clone(t))
                } else {
                    let mut cloned = (**t).clone();
                    cloned.sym = next_sym;
                    Self::TagForm(Arc::new(cloned))
                }
            }
            Self::Counter(v) => Self::Counter(*v),
            Self::PackageActive(p) => Self::PackageActive(*p),
            Self::Delimiter(d) => Self::Delimiter(*d),
            Self::ColumnSpec { arity, template } => Self::ColumnSpec {
                arity: *arity,
                template: Arc::clone(template),
            },
        }
    }

    /// Interner-independent 128-bit payload witness hash.
    #[inline]
    pub(crate) fn witness_hash128(&self) -> u128 {
        match self {
            Self::ControlSeq(c) | Self::ActiveChar(c) => c.witness_hash128,
            Self::Environment(e) => e.witness_hash128,
            Self::Label(l) => l.witness_hash128,
            Self::Color(c) => {
                let mut h = ParseHasher128::new(0x434F_4C4F_525F_5754);
                c.paint.hash(&mut ParseStdHasher(&mut h));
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
            Self::Delimiter(d) => {
                let mut h = ParseHasher128::new(0x4445_4C49_4D5F_5754);
                match d {
                    Some(ch) => {
                        h.write_u8(1);
                        h.write_u32(*ch as u32);
                    }
                    None => h.write_u8(0),
                }
                h.finish()
            }
            Self::ColumnSpec { arity, template } => {
                let mut h = ParseHasher128::new(0x434F_4C53_5045_4357);
                h.write_u8(*arity);
                h.write_bytes(template.as_bytes());
                h.finish()
            }
        }
    }
}

#[inline]
fn slot_zobrist128(ns: NamespaceId, key: &SymKey, val: &BindingValue) -> u128 {
    let mut h = ParseHasher128::new(0x454E_565F_534C_4F54);
    h.write_u8(ns.0);
    h.write_u64(key.hash64);
    h.write_bytes(key.name.as_bytes());
    h.write_u128(val.witness_hash128());
    h.finish()
}

#[inline]
fn compute_pkg_order_hash128(order: &[PkgId]) -> u128 {
    let mut h = ParseHasher128::new(0x504B_475F_4F52_4452);
    h.write_u32(order.len() as u32);
    for p in order {
        h.write_u8(p.0);
    }
    h.finish()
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

/// Interner-independent environment mutations recorded during a cached chunk/subtree parse (`§5.3`).
///
/// Maintains an $O(1)$ `(NamespaceId, SymKey)` index alongside ordered tombstone-compacted entries
/// so formulas with thousands of distinct top-level definitions never incur $O(n^2)$ scans
/// (`Codex #4876272210`).
#[derive(Clone, Debug, Default)]
pub(crate) struct EnvDeltaMap {
    entries: Vec<Option<(NamespaceId, SymKey, Option<BindingValue>)>>,
    index: HashMap<(NamespaceId, SymKey), usize>,
    pub(crate) activated_pkgs: Vec<PkgId>,
    pub(crate) active_tag_form: Option<Option<SymKey>>,
}

impl PartialEq for EnvDeltaMap {
    fn eq(&self, other: &Self) -> bool {
        self.index.len() == other.index.len()
            && self.activated_pkgs == other.activated_pkgs
            && self.active_tag_form == other.active_tag_form
            && self.iter_entries().eq(other.iter_entries())
    }
}

impl Eq for EnvDeltaMap {}

impl EnvDeltaMap {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.index.is_empty() && self.activated_pkgs.is_empty() && self.active_tag_form.is_none()
    }

    #[inline]
    pub(crate) fn contains(&self, ns: NamespaceId, key: &SymKey) -> bool {
        self.index.contains_key(&(ns, key.clone()))
    }

    #[inline]
    pub(crate) fn iter_entries(
        &self,
    ) -> impl Iterator<Item = &(NamespaceId, SymKey, Option<BindingValue>)> {
        self.entries.iter().flatten()
    }

    pub(crate) fn record_binding(
        &mut self,
        ns: NamespaceId,
        key: SymKey,
        val: Option<BindingValue>,
    ) {
        let lookup_key = (ns, key.clone());
        if let Some(&pos) = self.index.get(&lookup_key) {
            self.entries[pos] = Some((ns, key, val));
        } else {
            let pos = self.entries.len();
            self.index.insert(lookup_key, pos);
            self.entries.push(Some((ns, key, val)));
        }
    }

    pub(crate) fn remove_binding(&mut self, ns: NamespaceId, key: &SymKey) {
        if let Some(pos) = self.index.remove(&(ns, key.clone())) {
            self.entries[pos] = None;
            let dead = self.entries.len().saturating_sub(self.index.len());
            if self.entries.len() >= 32 && dead.saturating_mul(2) > self.entries.len() {
                self.entries.retain(Option::is_some);
                self.index.clear();
                for (idx, slot) in self.entries.iter().enumerate() {
                    if let Some((n, k, _)) = slot {
                        self.index.insert((*n, k.clone()), idx);
                    }
                }
            }
        }
    }

    pub(crate) fn merge_from(&mut self, other: &Self) {
        for (ns, key, val) in other.iter_entries() {
            self.record_binding(*ns, key.clone(), val.clone());
        }
        for &pkg in &other.activated_pkgs {
            if !self.activated_pkgs.contains(&pkg) {
                self.activated_pkgs.push(pkg);
            }
        }
        if let Some(ref tf) = other.active_tag_form {
            self.active_tag_form = Some(tf.clone());
        }
    }
}

/// Combined local-group and global environment delta attached to a `ParseCache` entry (§5.3).
///
/// Invariant (`Codex #4874206871`): `local_delta` holds ONLY local assignments that were NOT
/// subsequently superseded by a global assignment in the same chunk; if `\gdef\a{x}\def\a{y}`
/// runs in one chunk, `global_delta` records `\a = x` AND `local_delta` records the trailing
/// local override `\a = y`, replayed in that exact order!
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChunkEnvDelta {
    /// Trailing local assignments (`\def`, `\newcommand`, `\let`) surviving into downstream siblings of the same group.
    pub(crate) local_delta: EnvDeltaMap,
    /// Global assignments (`\gdef`, `\xdef`, `\global\def`, `\definecolor`, `\require`, `autoload`).
    pub(crate) global_delta: EnvDeltaMap,
}

impl ChunkEnvDelta {
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.local_delta.is_empty() && self.global_delta.is_empty()
    }

    #[inline]
    pub(crate) fn contains_binding(&self, ns: NamespaceId, key: &SymKey) -> bool {
        self.local_delta.contains(ns, key) || self.global_delta.contains(ns, key)
    }

    /// Merges a sequential sibling delta (`self` followed by `next` in the same group scope).
    pub(crate) fn merge_sequential(&mut self, next: &Self) {
        for (ns, key, val) in next.global_delta.iter_entries() {
            self.global_delta
                .record_binding(*ns, key.clone(), val.clone());
            self.local_delta.remove_binding(*ns, key);
        }
        for &pkg in &next.global_delta.activated_pkgs {
            if !self.global_delta.activated_pkgs.contains(&pkg) {
                self.global_delta.activated_pkgs.push(pkg);
            }
        }
        if let Some(ref tf) = next.global_delta.active_tag_form {
            self.global_delta.active_tag_form = Some(tf.clone());
        }
        self.local_delta.merge_from(&next.local_delta);
    }

    /// Merges a closed nested group's surviving global delta into its enclosing parent scope.
    pub(crate) fn merge_global_from_closed_child(&mut self, child_global: &EnvDeltaMap) {
        for (ns, key, val) in child_global.iter_entries() {
            self.global_delta
                .record_binding(*ns, key.clone(), val.clone());
            self.local_delta.remove_binding(*ns, key);
        }
        for &pkg in &child_global.activated_pkgs {
            if !self.global_delta.activated_pkgs.contains(&pkg) {
                self.global_delta.activated_pkgs.push(pkg);
            }
        }
        if let Some(ref tf) = child_global.active_tag_form {
            self.global_delta.active_tag_form = Some(tf.clone());
        }
    }
}

/// Witness of a single `(NamespaceId, SymKey)` probe in [`CompactReadSet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProbeWitness {
    /// Symbol was unbound (`None`) when probed (negative probe!).
    Absent,
    /// Symbol was bound to a value with exact payload + `witness_hash128` (CoW `Arc::ptr_eq` fast path!).
    Present(BindingValue),
}

/// Positive + negative dependency read-set validating `ParseCache` hits across snapshots (§5.3).
#[derive(Clone, Debug, Default)]
pub(crate) struct CompactReadSet {
    probes: Vec<(NamespaceId, SymKey, ProbeWitness)>,
    probe_index: HashMap<(NamespaceId, SymKey), usize>,
    /// Exact 128-bit digest of all non-binding entry state (`pkg_order`, `active_pkgs`,
    /// `autoload_pkgs`, `active_tag_form`) observed on entry (`Codex #4876682094`, `Claude #4876688346`).
    expected_config_hash128: Option<u128>,
    required_active_pkgs: PkgMask,
    forbid_active_pkgs: PkgMask,
    required_autoload_pkgs: PkgMask,
    /// Bitmask of namespaces (`1u16 << ns.0`) read in full on scope entry (`Codex #4921313414`).
    full_ns_mask: u16,
    /// Per-namespace Zobrist hashes observed at the entry of this scope.
    entry_ns_hashes: [u128; NamespaceId::COUNT],
}

impl PartialEq for CompactReadSet {
    fn eq(&self, other: &Self) -> bool {
        if self.expected_config_hash128 != other.expected_config_hash128
            || self.required_active_pkgs != other.required_active_pkgs
            || self.forbid_active_pkgs != other.forbid_active_pkgs
            || self.required_autoload_pkgs != other.required_autoload_pkgs
            || self.full_ns_mask != other.full_ns_mask
            || self.probes != other.probes
        {
            return false;
        }
        if self.full_ns_mask != 0 {
            for ns_idx in 0..NamespaceId::COUNT {
                if (self.full_ns_mask & (1u16 << ns_idx)) != 0
                    && self.entry_ns_hashes[ns_idx] != other.entry_ns_hashes[ns_idx]
                {
                    return false;
                }
            }
        }
        true
    }
}

impl Eq for CompactReadSet {}

impl CompactReadSet {
    #[inline]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub(crate) fn with_entry_ns_hashes(entry_ns_hashes: [u128; NamespaceId::COUNT]) -> Self {
        Self {
            entry_ns_hashes,
            ..Self::default()
        }
    }

    #[inline]
    pub(crate) fn record_namespace_snapshot(&mut self, ns: NamespaceId) {
        self.full_ns_mask |= 1u16 << ns.0;
    }

    #[inline]
    pub(crate) fn full_ns_mask(&self) -> u16 {
        self.full_ns_mask
    }

    #[inline]
    pub(crate) fn iter_probes(&self) -> impl Iterator<Item = (NamespaceId, &str)> + '_ {
        self.probes
            .iter()
            .map(|(ns, key, _)| (*ns, key.name.as_ref()))
    }

    /// Records the *initial* environment state observed before any chunk-local write to `(ns, key)`.
    pub(crate) fn record_probe(
        &mut self,
        ns: NamespaceId,
        key: SymKey,
        val: Option<&BindingValue>,
    ) {
        let lookup_key = (ns, key.clone());
        if self.probe_index.contains_key(&lookup_key) {
            return;
        }
        let idx = self.probes.len();
        self.probe_index.insert(lookup_key, idx);
        let witness = match val {
            None => ProbeWitness::Absent,
            Some(v) => ProbeWitness::Present(v.clone()),
        };
        self.probes.push((ns, key, witness));
    }

    #[inline]
    pub(crate) fn record_pkg_requirement(
        &mut self,
        config_hash128: u128,
        active: PkgMask,
        autoload_checked_inactive: PkgMask,
    ) {
        if self.expected_config_hash128.is_none() {
            self.expected_config_hash128 = Some(config_hash128);
        }
        self.required_active_pkgs = self.required_active_pkgs.union(active);
        self.forbid_active_pkgs = self.forbid_active_pkgs.union(autoload_checked_inactive);
    }

    #[inline]
    pub(crate) fn record_autoload_used(&mut self, pkg: PkgId) {
        self.required_autoload_pkgs.insert(pkg);
    }

    pub(crate) fn merge_from_child(&mut self, child: &Self, prior_writes: &ChunkEnvDelta) {
        let prior_mutated_config = !prior_writes.global_delta.activated_pkgs.is_empty()
            || !prior_writes.local_delta.activated_pkgs.is_empty()
            || prior_writes.global_delta.active_tag_form.is_some()
            || prior_writes.local_delta.active_tag_form.is_some();
        if self.expected_config_hash128.is_none() && !prior_mutated_config {
            self.expected_config_hash128 = child.expected_config_hash128;
        }
        self.required_active_pkgs = self.required_active_pkgs.union(child.required_active_pkgs);
        self.forbid_active_pkgs = self.forbid_active_pkgs.union(child.forbid_active_pkgs);
        self.required_autoload_pkgs = self
            .required_autoload_pkgs
            .union(child.required_autoload_pkgs);
        self.full_ns_mask |= child.full_ns_mask;
        for (ns, key, wit) in &child.probes {
            // Do not hoist probes of symbols already written earlier inside this chunk!
            let lookup_key = (*ns, key.clone());
            if !prior_writes.contains_binding(*ns, key)
                && !self.probe_index.contains_key(&lookup_key)
            {
                let idx = self.probes.len();
                self.probe_index.insert(lookup_key, idx);
                self.probes.push((*ns, key.clone(), wit.clone()));
            }
        }
    }

    /// Merges symbol probes, whole-namespace snapshots, and autoload requirements from a
    /// sandboxed sub-evaluation on `Host` without adopting synthetic sandbox config overrides.
    pub(crate) fn merge_sandbox_reads_from_child(
        &mut self,
        child: &Self,
        prior_writes: &ChunkEnvDelta,
    ) {
        self.required_autoload_pkgs = self
            .required_autoload_pkgs
            .union(child.required_autoload_pkgs);
        self.full_ns_mask |= child.full_ns_mask;
        for (ns, key, wit) in &child.probes {
            let lookup_key = (*ns, key.clone());
            if !prior_writes.contains_binding(*ns, key)
                && !self.probe_index.contains_key(&lookup_key)
            {
                let idx = self.probes.len();
                self.probe_index.insert(lookup_key, idx);
                self.probes.push((*ns, key.clone(), wit.clone()));
            }
        }
    }

    /// Verifies exact equality of non-binding environment configuration (`pkg_order`, `active_pkgs`,
    /// `autoload_pkgs`, `active_tag_form`), autoload permissions, whole-namespace snapshots, and
    /// every probed binding against `env` (`Codex #4876095636`, `Codex #4876682094`, `Claude #4876688346`)!
    pub(crate) fn matches_exact(&self, env: &BindingEnv) -> bool {
        if let Some(exp_cfg) = self.expected_config_hash128
            && env.non_binding_config_hash128() != exp_cfg
        {
            return false;
        }
        if (env.active_pkgs.0 & self.required_active_pkgs.0) != self.required_active_pkgs.0 {
            return false;
        }
        if (env.active_pkgs.0 & self.forbid_active_pkgs.0) != 0 {
            return false;
        }
        if (env.autoload_pkgs.0 & self.required_autoload_pkgs.0) != self.required_autoload_pkgs.0 {
            return false;
        }
        if self.full_ns_mask != 0 {
            let cur_hashes = env.per_ns_hashes();
            for (ns_idx, (&cur_h, &exp_h)) in cur_hashes
                .iter()
                .zip(self.entry_ns_hashes.iter())
                .enumerate()
            {
                if (self.full_ns_mask & (1u16 << ns_idx)) != 0 && cur_h != exp_h {
                    return false;
                }
            }
        }
        for (ns, key, expected) in &self.probes {
            let current = env
                .lookup_symbol(&key.name)
                .and_then(|sym| env.get_raw(*ns, sym));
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
    pub(crate) fn intersects_changed_symbols(&self, changed: &[(NamespaceId, SymKey)]) -> bool {
        changed.iter().any(|(cn, ck)| {
            (self.full_ns_mask & (1u16 << cn.0)) != 0
                || self.probe_index.contains_key(&(*cn, ck.clone()))
        })
    }
}

fn virtual_atom_sem_eq(a: &VirtualAtom, b: &VirtualAtom) -> bool {
    a.kind == b.kind
        && a.text == b.text
        && a.frozen_elem == b.frozen_elem
        && a.alias_sym.is_some() == b.alias_sym.is_some()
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
        (BindingValue::ControlSeq(ca), BindingValue::ControlSeq(cb))
        | (BindingValue::ActiveChar(ca), BindingValue::ActiveChar(cb)) => {
            Arc::ptr_eq(ca, cb)
                || (ca.witness_hash128 == cb.witness_hash128
                    && ca.is_undefined_tombstone == cb.is_undefined_tombstone
                    && ca.is_unexpandable_token == cb.is_unexpandable_token
                    && ca.frozen_element == cb.frozen_element
                    && ca.arity == cb.arity
                    && opt_virtual_atoms_sem_eq(&ca.opt_default, &cb.opt_default)
                    && ca.leading_prefix == cb.leading_prefix
                    && ca.param_delimiters == cb.param_delimiters
                    && (Arc::ptr_eq(&ca.body, &cb.body) || macro_body_sem_eq(&ca.body, &cb.body))
                    && ca.shape == cb.shape)
        }
        (BindingValue::Environment(ea), BindingValue::Environment(eb)) => {
            Arc::ptr_eq(ea, eb)
                || (ea.witness_hash128 == eb.witness_hash128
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
                    && la.tag_text == lb.tag_text
                    && (Arc::ptr_eq(&la.captured_bindings, &lb.captured_bindings)
                        || (la.captured_bindings.len() == lb.captured_bindings.len()
                            && la
                                .captured_bindings
                                .iter()
                                .zip(lb.captured_bindings.iter())
                                .all(|((na, ka, va), (nb, kb, vb))| {
                                    na == nb && ka == kb && binding_values_fast_eq(va, vb)
                                }))))
        }
        (BindingValue::Color(ca), BindingValue::Color(cb)) => ca.paint == cb.paint,
        (BindingValue::TagForm(ta), BindingValue::TagForm(tb)) => {
            Arc::ptr_eq(ta, tb)
                || (ta.witness_hash128 == tb.witness_hash128
                    && ta.open == tb.open
                    && ta.close == tb.close
                    && ta.inner_cmd == tb.inner_cmd
                    && ta.open_item == tb.open_item
                    && ta.close_item == tb.close_item)
        }
        (BindingValue::Counter(va), BindingValue::Counter(vb)) => va == vb,
        (BindingValue::PackageActive(pa), BindingValue::PackageActive(pb)) => pa == pb,
        (BindingValue::Delimiter(da), BindingValue::Delimiter(db)) => da == db,
        (
            BindingValue::ColumnSpec {
                arity: aa,
                template: ta,
            },
            BindingValue::ColumnSpec {
                arity: ab,
                template: tb,
            },
        ) => aa == ab && (Arc::ptr_eq(ta, tb) || *ta == *tb),
        _ => false,
    }
}

type NamespaceMaps = [Arc<HashMap<SymbolId, NsSlot>>; NamespaceId::COUNT];

/// Pure CoW value-type 10-namespace binding environment (`INV-3`, `INV-8`, `INV-9`:
/// zero `RwLock`, zero `Atomic*`, zero interior mutability on `Send + Sync` snapshots).
#[derive(Clone, Debug)]
pub(crate) struct BindingEnv {
    pub(crate) owner_id: u64,
    pub(crate) epoch: EnvEpoch,
    next_global_gen: u64,
    interner: SymbolInterner,
    namespaces: NamespaceMaps,
    /// Incremental $O(1)$ Zobrist sum over active `(NamespaceId, SymKey, witness_hash128)` bindings.
    ns_hash128: u128,
    /// Incremental $O(1)$ per-namespace Zobrist sums for whole-namespace read witnesses (`Codex #4921313414`).
    per_ns_hash128: [u128; NamespaceId::COUNT],
    active_pkgs: PkgMask,
    autoload_pkgs: PkgMask,
    /// Priority-ordered package list (`pkg_order[0]` = highest priority, rank `0`).
    pkg_order: Arc<Vec<PkgId>>,
    /// $O(1)$ priority rank table (`0..64` when active, `u16::MAX` when inactive) so multi-package
    /// trigger overrides resolve in $O(1)$ without linear scanning `pkg_order` (`Claude #4872751346`).
    pkg_ranks: [u16; 64],
    pkg_hash128: u128,
    active_tag_form: Option<SymbolId>,
    config_options: Arc<OptionList>,
    options_hash128: u128,
    max_macros: u32,
    max_buffer: u32,
    /// Formula-local TeX group save-stack (`{...}`, `\left..\middle..\right`, `\begin..\end`).
    undo_frames: Vec<usize>,
    undo_log: Vec<LocalUndoEntry>,
    /// Persistent MathJax `begingroup` snapshots `(namespaces, ns_hash128, per_ns_hash128)` surviving across formulas.
    begingroup_stack: Vec<(NamespaceMaps, u128, [u128; NamespaceId::COUNT])>,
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
        let base_order = vec![PkgId::BASE];
        let pkg_hash128 = compute_pkg_order_hash128(&base_order);
        Self {
            owner_id,
            epoch: EnvEpoch(1),
            next_global_gen: 0,
            interner: SymbolInterner::new(),
            namespaces: std::array::from_fn(|_| Arc::new(HashMap::new())),
            ns_hash128: 0,
            per_ns_hash128: [0; NamespaceId::COUNT],
            active_pkgs: PkgMask::BASE_ONLY,
            autoload_pkgs: PkgMask::EMPTY,
            pkg_order: Arc::new(base_order),
            pkg_ranks,
            pkg_hash128,
            active_tag_form: None,
            config_options: Arc::new(OptionList::new()),
            options_hash128: 0,
            max_macros: DEFAULT_MAX_MACROS,
            max_buffer: DEFAULT_MAX_BUFFER,
            undo_frames: Vec::new(),
            undo_log: Vec::new(),
            begingroup_stack: Vec::new(),
            begingroup_sandbox_base: 0,
            global_since_begingroup: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn per_ns_hashes(&self) -> [u128; NamespaceId::COUNT] {
        self.per_ns_hash128
    }

    pub(crate) fn with_prioritized_packages(
        owner_id: u64,
        ordered_pkgs: &[PkgId],
        autoload_pkgs: PkgMask,
    ) -> Self {
        let mut env = Self::new(owner_id);
        env.autoload_pkgs = autoload_pkgs;
        let mut deduped = Vec::with_capacity(ordered_pkgs.len());
        let mut active = PkgMask::EMPTY;
        let mut ranks = [u16::MAX; 64];
        for &pkg in ordered_pkgs {
            if !active.contains(pkg) {
                let rank = deduped.len() as u16;
                active.insert(pkg);
                deduped.push(pkg);
                if (pkg.0 as usize) < 64 {
                    ranks[pkg.0 as usize] = rank;
                }
            }
        }
        env.pkg_hash128 = compute_pkg_order_hash128(&deduped);
        env.active_pkgs = active;
        env.pkg_order = Arc::new(deduped);
        env.pkg_ranks = ranks;
        env
    }

    pub(crate) fn with_packages(
        owner_id: u64,
        default_pkgs: &[(PkgId, i16)],
        host_extra_pkgs: &[PkgId],
        autoload_pkgs: PkgMask,
    ) -> Self {
        let mut entries: Vec<(i16, usize, PkgId)> = Vec::new();
        for (ord, &pkg) in host_extra_pkgs.iter().enumerate() {
            entries.push((-1, ord, pkg));
        }
        let offset = host_extra_pkgs.len();
        for (ord, &(pkg, prio)) in default_pkgs.iter().enumerate() {
            if !entries.iter().any(|(_, _, p)| *p == pkg) {
                entries.push((prio, offset + ord, pkg));
            }
        }
        entries.sort_by_key(|&(prio, ord, _)| (prio, ord));
        let ordered: Vec<PkgId> = entries.into_iter().map(|(_, _, p)| p).collect();
        Self::with_prioritized_packages(owner_id, &ordered, autoload_pkgs)
    }

    #[inline]
    fn bump_epoch(&mut self) {
        self.epoch = EnvEpoch(self.epoch.0.wrapping_add(1));
    }

    pub(crate) fn set_config_options(&mut self, opts: Arc<OptionList>) {
        self.options_hash128 = compute_options_hash128(&opts);
        self.config_options = opts;
        self.bump_epoch();
    }

    #[inline]
    pub(crate) fn config_options(&self) -> &Arc<OptionList> {
        &self.config_options
    }

    pub(crate) fn set_budget_limits(&mut self, max_macros: u32, max_buffer: u32) {
        self.max_macros = max_macros;
        self.max_buffer = max_buffer;
        self.bump_epoch();
    }

    #[inline]
    pub(crate) fn max_macros(&self) -> u32 {
        self.max_macros
    }

    #[inline]
    pub(crate) fn max_buffer(&self) -> u32 {
        self.max_buffer
    }

    pub(crate) fn with_packages_and_ranks(
        active_pkgs: PkgMask,
        autoload_pkgs: PkgMask,
        pkg_ranks: [u16; 64],
    ) -> Self {
        let mut env = Self::new(1);
        let mut ordered: Vec<(u16, PkgId)> = (0u8..64)
            .filter_map(|idx| {
                let pkg = PkgId(idx);
                let rank = pkg_ranks[idx as usize];
                (active_pkgs.contains(pkg) && rank != u16::MAX).then_some((rank, pkg))
            })
            .collect();
        ordered.sort_by_key(|&(rank, idx)| (rank, idx.0));
        let ordered_pkgs: Vec<PkgId> = ordered.into_iter().map(|(_, p)| p).collect();
        env.pkg_hash128 = compute_pkg_order_hash128(&ordered_pkgs);
        env.active_pkgs = active_pkgs;
        env.autoload_pkgs = autoload_pkgs;
        env.pkg_order = Arc::new(ordered_pkgs);
        env.pkg_ranks = pkg_ranks;
        env
    }

    pub(crate) fn set_initial_binding(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        val: BindingValue,
    ) {
        self.next_global_gen += 1;
        let global_gen = self.next_global_gen;
        let _ = self.raw_put_slot(ns, sym, Some(NsSlot { val, global_gen }));
        self.bump_epoch();
    }

    pub(crate) fn set_active_tag_form(&mut self, sym: Option<SymbolId>) {
        self.active_tag_form = sym;
        self.bump_epoch();
    }

    #[inline]
    pub(crate) fn peek_unrecorded(&self, ns: NamespaceId, sym: SymbolId) -> Option<&BindingValue> {
        self.get_raw(ns, sym)
    }

    pub(crate) fn set_active_tag_form_recorded(
        &mut self,
        sym: Option<SymbolId>,
        delta: &mut ChunkEnvDelta,
    ) {
        self.active_tag_form = sym;
        delta.global_delta.active_tag_form = Some(sym.map(|s| self.interner.sym_key(s)));
        self.bump_epoch();
    }

    #[inline]
    pub(crate) fn has_any_bindings_in(&self, ns: NamespaceId) -> bool {
        self.namespaces
            .get(ns.0 as usize)
            .is_some_and(|m| !m.is_empty())
    }

    /// 128-bit digest of all non-binding configuration (`pkg_order`, `active_pkgs`,
    /// `autoload_pkgs`, `active_tag_form`, `options_hash128`, `max_macros`, `max_buffer`)
    /// (`Codex #4876682094`, `Claude #4876688346`).
    #[inline]
    pub(crate) fn non_binding_config_hash128(&self) -> u128 {
        let mut h = ParseHasher128::new(0x454E_565F_4346_4731);
        h.write_u128(self.pkg_hash128);
        h.write_u64(self.active_pkgs.0);
        h.write_u64(self.autoload_pkgs.0);
        h.write_u128(self.options_hash128);
        h.write_u32(self.max_macros);
        h.write_u32(self.max_buffer);
        match self.active_tag_form {
            Some(tf) => {
                let key = self.interner.sym_key(tf);
                h.write_u8(1);
                h.write_u64(key.hash64);
                h.write_bytes(key.name.as_bytes());
            }
            None => h.write_u8(0),
        }
        h.finish()
    }

    /// $O(1)$ interner-independent 128-bit state witness distinguishing diverged clones without
    /// shared `AtomicU64` allocators (`Codex #4872117209`, `Claude #4874302324`).
    #[inline]
    pub(crate) fn state_witness128(&self) -> u128 {
        let mut h = ParseHasher128::new(0x454E_565F_5749_544E);
        h.write_u64(self.owner_id);
        h.write_u128(self.ns_hash128);
        h.write_u128(self.non_binding_config_hash128());
        h.write_u64(self.begingroup_stack.len() as u64);
        h.write_u64(self.begingroup_sandbox_base as u64);
        h.finish()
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
    pub(crate) fn pkg_hash128(&self) -> u128 {
        self.pkg_hash128
    }

    #[inline]
    pub(crate) fn pkg_ranks(&self) -> &[u16; 64] {
        &self.pkg_ranks
    }

    #[inline]
    pub(crate) fn active_tag_form(&self) -> Option<SymbolId> {
        self.active_tag_form
    }

    #[inline]
    pub(crate) fn interner_len(&self) -> usize {
        self.interner.len()
    }

    /// Compacts dead intermediate symbol names (`\a`, `\al`, `\alp`, half-typed environment/color
    /// names) out of `self.interner` whenever dead entries exceed $2 \cdot K_{\text{live}} + 64$,
    /// bounding session memory strictly by live bindings (`Claude #4874302324`)!
    pub(crate) fn compact_interner_if_needed(&mut self) {
        if !self.undo_frames.is_empty() {
            return;
        }
        let active_slots: usize = self.namespaces.iter().map(|m| m.len()).sum();
        let bg_slots: usize = self
            .begingroup_stack
            .iter()
            .map(|(ms, _, _)| ms.iter().map(|m| m.len()).sum::<usize>())
            .sum();
        let live_upper = active_slots
            .saturating_add(bg_slots)
            .saturating_add(self.global_since_begingroup.len())
            .saturating_add(usize::from(self.active_tag_form.is_some()));

        if self.interner.len() <= live_upper.saturating_mul(2).saturating_add(64) {
            return;
        }

        let old_interner = self.interner.clone();
        let mut new_interner = SymbolInterner::new();

        let remap_maps = |maps: &NamespaceMaps,
                          old_int: &SymbolInterner,
                          new_int: &mut SymbolInterner|
         -> NamespaceMaps {
            std::array::from_fn(|ns_idx| {
                let src = &maps[ns_idx];
                if src.is_empty() {
                    return Arc::new(HashMap::new());
                }
                let mut dst = HashMap::with_capacity(src.len());
                for (&old_sym, slot) in src.iter() {
                    let new_sym = new_int.intern_sym_key(&old_int.sym_key(old_sym));
                    let new_val = slot.val.remap_all_symbols(old_int, new_int);
                    dst.insert(
                        new_sym,
                        NsSlot {
                            val: new_val,
                            global_gen: slot.global_gen,
                        },
                    );
                }
                Arc::new(dst)
            })
        };

        self.namespaces = remap_maps(&self.namespaces, &old_interner, &mut new_interner);
        for (bg_maps, _, _) in &mut self.begingroup_stack {
            *bg_maps = remap_maps(bg_maps, &old_interner, &mut new_interner);
        }
        for (_, sym, slot_opt) in &mut self.global_since_begingroup {
            *sym = new_interner.intern_sym_key(&old_interner.sym_key(*sym));
            if let Some(slot) = slot_opt {
                slot.val = slot.val.remap_all_symbols(&old_interner, &mut new_interner);
            }
        }
        if let Some(tf) = self.active_tag_form {
            self.active_tag_form = Some(new_interner.intern_sym_key(&old_interner.sym_key(tf)));
        }
        self.undo_log.clear();
        self.interner = new_interner;
    }

    /// Structural semantic comparison of persistent environment state for differential testing.
    #[cfg(test)]
    pub(crate) fn semantically_eq(&self, other: &Self) -> bool {
        if self.active_pkgs != other.active_pkgs
            || self.pkg_order != other.pkg_order
            || self.options_hash128 != other.options_hash128
            || self.max_macros != other.max_macros
            || self.max_buffer != other.max_buffer
            || self.begingroup_stack.len() != other.begingroup_stack.len()
            || self.begingroup_sandbox_base != other.begingroup_sandbox_base
        {
            return false;
        }
        let tf_a = self.active_tag_form.map(|s| self.resolve_symbol_arc(s));
        let tf_b = other.active_tag_form.map(|s| other.resolve_symbol_arc(s));
        if tf_a != tf_b {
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

    #[inline]
    pub(crate) fn intern_symbol(&mut self, text: &str) -> SymbolId {
        self.interner.intern(text)
    }

    #[inline]
    pub(crate) fn intern_sym_key(&mut self, key: &SymKey) -> SymbolId {
        self.interner.intern_sym_key(key)
    }

    #[inline]
    pub(crate) fn lookup_symbol(&self, text: &str) -> Option<SymbolId> {
        self.interner.lookup(text)
    }

    #[inline]
    pub(crate) fn resolve_symbol_arc(&self, id: SymbolId) -> Arc<str> {
        self.interner.resolve_arc(id)
    }

    #[inline]
    pub(crate) fn sym_key(&self, id: SymbolId) -> SymKey {
        self.interner.sym_key(id)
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

    #[inline]
    pub(crate) fn current_def_id_by_key(&self, ns: NamespaceId, key: &SymKey) -> Option<DefId> {
        self.lookup_symbol(&key.name)
            .and_then(|sym| self.current_def_id(ns, sym))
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
            // `with_def_id` preserves `witness_hash128`, so `ns_hash128` is invariant!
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

    pub(crate) fn peek_active_char_unrecorded(
        &self,
        ch_str: &str,
    ) -> Option<&Arc<UserControlSeqDef>> {
        let sym = self.lookup_symbol(ch_str)?;
        match self.get_raw(NamespaceId::ACTIVE_CHAR, sym)? {
            BindingValue::ActiveChar(def) => Some(def),
            _ => None,
        }
    }

    pub(crate) fn peek_env_by_id_unrecorded(&self, sym: SymbolId) -> Option<&Arc<UserEnvDef>> {
        match self.get_raw(NamespaceId::ENVIRONMENT, sym)? {
            BindingValue::Environment(def) => Some(def),
            _ => None,
        }
    }

    /// Iterates over all active `(sym, name, value)` entries in `ns` without recording probes.
    pub(crate) fn iter_namespace_unrecorded(
        &self,
        ns: NamespaceId,
    ) -> impl Iterator<Item = (SymbolId, Arc<str>, &BindingValue)> + '_ {
        self.namespaces[ns.0 as usize]
            .iter()
            .map(|(&sym, slot)| (sym, self.interner.resolve_arc(sym), &slot.val))
    }

    /// Enables `pkg` on an isolated scratch `BindingEnv` clone without recording a `ChunkEnvDelta`.
    pub(crate) fn enable_package_unrecorded(&mut self, pkg: PkgId) {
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
            self.pkg_hash128 = compute_pkg_order_hash128(&self.pkg_order);
        }
        self.bump_epoch();
    }

    /// Probes `(ns, sym)` and records BOTH positive and negative hits into `read_set` (`INV-3`),
    /// skipping symbols already written earlier in the active scope!
    pub(crate) fn probe(
        &self,
        ns: NamespaceId,
        sym: SymbolId,
        read_set: &mut CompactReadSet,
        prior_writes: &ChunkEnvDelta,
    ) -> Option<&BindingValue> {
        let val = self.get_raw(ns, sym);
        let key = self.interner.sym_key(sym);
        if !prior_writes.contains_binding(ns, &key) {
            read_set.record_probe(ns, key, val);
        }
        val
    }

    /// Single Zobrist-maintaining primitive for mutating `self.namespaces[ns]` in $O(1)$.
    fn raw_put_slot(
        &mut self,
        ns: NamespaceId,
        sym: SymbolId,
        new_slot: Option<NsSlot>,
    ) -> Option<NsSlot> {
        let key = self.interner.sym_key(sym);
        let ns_idx = ns.0 as usize;
        let map = Arc::make_mut(&mut self.namespaces[ns_idx]);
        let old_slot = match new_slot {
            Some(ref next) => {
                let z = slot_zobrist128(ns, &key, &next.val);
                self.ns_hash128 = self.ns_hash128.wrapping_add(z);
                self.per_ns_hash128[ns_idx] = self.per_ns_hash128[ns_idx].wrapping_add(z);
                map.insert(sym, next.clone())
            }
            None => map.remove(&sym),
        };
        if let Some(ref old) = old_slot {
            let z_old = slot_zobrist128(ns, &key, &old.val);
            self.ns_hash128 = self.ns_hash128.wrapping_sub(z_old);
            self.per_ns_hash128[ns_idx] = self.per_ns_hash128[ns_idx].wrapping_sub(z_old);
        }
        old_slot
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
            let _ = self.raw_put_slot(entry.ns, entry.sym, entry.prev);
        }
        if mutated {
            self.bump_epoch();
        }
    }

    /// Unwinds any remaining formula-local `{...}` save-stack frames (preserving `\gdef` globals).
    #[allow(dead_code)]
    pub(crate) fn unwind_formula_groups(&mut self) {
        while !self.undo_frames.is_empty() {
            self.pop_group();
        }
    }

    /// Pushes a persistent MathJax `\begingroup` snapshot (`suite.tsv:1120-1154`, `Claude #4872751335`).
    /// Unclosed `\begingroup` frames persist across formulas without error.
    pub(crate) fn push_begingroup(&mut self) {
        self.begingroup_stack.push((
            self.namespaces.clone(),
            self.ns_hash128,
            self.per_ns_hash128,
        ));
        self.bump_epoch();
    }

    /// Pops a persistent MathJax `\endgroup` snapshot, returning `false` when no frame is open
    /// above `begingroup_sandbox_base` (so the `\endgroup` element emits `MissingBegingroup`).
    pub(crate) fn pop_endgroup(&mut self) -> bool {
        if self.begingroup_stack.len() <= self.begingroup_sandbox_base {
            return false;
        }
        let (mut restored, mut restored_hash, mut restored_per_ns) =
            self.begingroup_stack.pop().unwrap();
        self.apply_global_overrides_onto(&mut restored, &mut restored_hash, &mut restored_per_ns);
        self.namespaces = restored;
        self.ns_hash128 = restored_hash;
        self.per_ns_hash128 = restored_per_ns;
        if self.begingroup_stack.len() <= self.begingroup_sandbox_base {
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
        let (mut restored, mut restored_hash, mut restored_per_ns) =
            self.begingroup_stack[self.begingroup_sandbox_base].clone();
        self.begingroup_stack.truncate(self.begingroup_sandbox_base);
        self.apply_global_overrides_onto(&mut restored, &mut restored_hash, &mut restored_per_ns);
        self.namespaces = restored;
        self.ns_hash128 = restored_hash;
        self.per_ns_hash128 = restored_per_ns;
        self.global_since_begingroup.clear();
        self.bump_epoch();
    }

    /// Implements MathJax `\begingroupSandbox` (`pkg_catalog.rs:4400`).
    pub(crate) fn begingroup_sandbox(&mut self) {
        if self.begingroup_sandbox_base > 0 {
            let (base, base_hash, base_per_ns) = self.begingroup_stack[0].clone();
            self.namespaces = base;
            self.ns_hash128 = base_hash;
            self.per_ns_hash128 = base_per_ns;
            self.begingroup_stack.truncate(1);
            self.global_since_begingroup.clear();
            self.begingroup_sandbox_base = 1;
            self.bump_epoch();
            return;
        }
        if !self.begingroup_stack.is_empty() {
            let (mut base, mut base_hash, mut base_per_ns) = self.begingroup_stack[0].clone();
            self.apply_global_overrides_onto(&mut base, &mut base_hash, &mut base_per_ns);
            self.namespaces = base;
            self.ns_hash128 = base_hash;
            self.per_ns_hash128 = base_per_ns;
            self.begingroup_stack.clear();
            self.global_since_begingroup.clear();
        }
        self.begingroup_stack.push((
            self.namespaces.clone(),
            self.ns_hash128,
            self.per_ns_hash128,
        ));
        self.begingroup_sandbox_base = self.begingroup_stack.len();
        self.bump_epoch();
    }

    fn apply_global_overrides_onto(
        &self,
        target: &mut NamespaceMaps,
        target_hash: &mut u128,
        target_per_ns: &mut [u128; NamespaceId::COUNT],
    ) {
        for (ns, sym, slot_opt) in &self.global_since_begingroup {
            let key = self.interner.sym_key(*sym);
            let ns_idx = ns.0 as usize;
            let saved_gen = target[ns_idx].get(sym).map_or(0, |s| s.global_gen);
            match slot_opt {
                Some(g_slot) if g_slot.global_gen > saved_gen => {
                    let z_add = slot_zobrist128(*ns, &key, &g_slot.val);
                    *target_hash = target_hash.wrapping_add(z_add);
                    target_per_ns[ns_idx] = target_per_ns[ns_idx].wrapping_add(z_add);
                    if let Some(old) =
                        Arc::make_mut(&mut target[ns_idx]).insert(*sym, g_slot.clone())
                    {
                        let z_sub = slot_zobrist128(*ns, &key, &old.val);
                        *target_hash = target_hash.wrapping_sub(z_sub);
                        target_per_ns[ns_idx] = target_per_ns[ns_idx].wrapping_sub(z_sub);
                    }
                }
                None => {
                    if let Some(old) = Arc::make_mut(&mut target[ns_idx]).remove(sym) {
                        let z_sub = slot_zobrist128(*ns, &key, &old.val);
                        *target_hash = target_hash.wrapping_sub(z_sub);
                        target_per_ns[ns_idx] = target_per_ns[ns_idx].wrapping_sub(z_sub);
                    }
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
        let key = self.interner.sym_key(sym);
        if is_global {
            self.next_global_gen += 1;
            let g = self.next_global_gen;
            let new_slot = NsSlot {
                val: val.clone(),
                global_gen: g,
            };
            let _ = self.raw_put_slot(ns, sym, Some(new_slot.clone()));
            if self.begingroup_stack.len() > self.begingroup_sandbox_base {
                self.global_since_begingroup.push((ns, sym, Some(new_slot)));
            }
            delta
                .global_delta
                .record_binding(ns, key.clone(), Some(val));
            // Global assignment supersedes any prior local assignment to `(ns, key)` (`Codex #4874206871`)!
            delta.local_delta.remove_binding(ns, &key);
        } else {
            let saved_gen = self.namespaces[ns.0 as usize]
                .get(&sym)
                .map_or(0, |s| s.global_gen);
            let prev = self.raw_put_slot(
                ns,
                sym,
                Some(NsSlot {
                    val: val.clone(),
                    global_gen: saved_gen,
                }),
            );
            if !self.undo_frames.is_empty() {
                self.undo_log.push(LocalUndoEntry {
                    ns,
                    sym,
                    prev,
                    saved_global_gen: saved_gen,
                });
            }
            delta.local_delta.record_binding(ns, key, Some(val));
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
            self.pkg_hash128 = compute_pkg_order_hash128(&self.pkg_order);
        }
        if !delta.global_delta.activated_pkgs.contains(&pkg) {
            delta.global_delta.activated_pkgs.push(pkg);
        }
        self.bump_epoch();
    }

    /// Replays a cached [`ChunkEnvDelta`] on a `ParseCache` hit (`Codex #4870410590`, `#4874206871`,
    /// `Claude #4874302324`) in $O(|\Delta|)$!
    pub(crate) fn replay_chunk_delta(&mut self, delta: &ChunkEnvDelta) {
        if delta.is_empty() {
            return;
        }
        for (ns, key, val_opt) in delta.global_delta.iter_entries() {
            let sym = self.intern_sym_key(key);
            self.next_global_gen += 1;
            let g = self.next_global_gen;
            match val_opt {
                Some(v) => {
                    let slot = NsSlot {
                        val: v.with_primary_sym(sym),
                        global_gen: g,
                    };
                    let _ = self.raw_put_slot(*ns, sym, Some(slot.clone()));
                    if self.begingroup_stack.len() > self.begingroup_sandbox_base {
                        self.global_since_begingroup.push((*ns, sym, Some(slot)));
                    }
                }
                None => {
                    let _ = self.raw_put_slot(*ns, sym, None);
                    if self.begingroup_stack.len() > self.begingroup_sandbox_base {
                        self.global_since_begingroup.push((*ns, sym, None));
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
                    self.pkg_hash128 = compute_pkg_order_hash128(&self.pkg_order);
                }
            }
        }
        if let Some(ref tf_opt) = delta.global_delta.active_tag_form {
            self.active_tag_form = tf_opt.as_ref().map(|k| self.intern_sym_key(k));
        }
        // Replay trailing local overrides (including `\def\a{y}` after `\gdef\a{x}` in the same leaf!),
        // preserving `prev = Some(NsSlot { val: x, global_gen: g })` on `undo_log` if inside a group!
        for (ns, key, val_opt) in delta.local_delta.iter_entries() {
            let sym = self.intern_sym_key(key);
            let saved_gen = self.namespaces[ns.0 as usize]
                .get(&sym)
                .map_or(0, |s| s.global_gen);
            let next_slot = val_opt.as_ref().map(|v| NsSlot {
                val: v.with_primary_sym(sym),
                global_gen: saved_gen,
            });
            let prev = self.raw_put_slot(*ns, sym, next_slot);
            if !self.undo_frames.is_empty() {
                self.undo_log.push(LocalUndoEntry {
                    ns: *ns,
                    sym,
                    prev,
                    saved_global_gen: saved_gen,
                });
            }
        }
        self.bump_epoch();
    }
}
