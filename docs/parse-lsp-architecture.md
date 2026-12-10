# Unified Parse & LSP Architecture: Zero-Leak Core & Element-Hook Blueprint

Status: **code-level architectural blueprint** unifying Stage 1 (`src/cst.rs`), Stage 2 (`src/semantic/`), and domain sub-grammars (`src/mhchem/`) into a single, flaw-free **Parse Kernel (`parse::core`) + Self-Contained Syntax Elements (`parse::elements`)** architecture whose immutable [`ParseSnapshot`](#4-unified-parsesnapshot--single-source-of-truth-for-output-and-lsp) is simultaneously the **sole source of truth** for:

1. **Output (`src/compose/`, `equations.rs`, `linebreak.rs`, `render.rs`, `session.rs`)**: Deterministic `Q16.16` TeX Appendix G layout, equation numbering, Knuth-Plass line breaking, `RenderTape` (`FCTP`), `ShapeOutlines` (`FCGO`), and `noerrors` recovery (`IR_VERSION = 1`, [docs/ir.md](ir.md)).
2. **Full-Featured LSP (`src/lsp/` & `crates/formula-lsp`)**: Multi-error diagnostics with quick-fixes, semantic tokens (`full` / `range` / `delta`), lexical go-to-definition, find-references, safe scoped rename, context-exact completion, signature help, macro-expansion + live SVG hover previews, document/workspace symbols, structural selection/folding/linked-editing ranges, color swatches, inlay hints, and lossless grid-aligning formatting — running identically in native stdio servers and in-browser WebAssembly editors.

**Open-Closed Extensibility Guarantee**: `parse::core` and `lsp` are **100% syntax-agnostic and closed to modification**. Every grammatical construct in TeX, MathJax 4.1.3, `amsmath`, `mathtools`, `physics`, `mhchem`, `bussproofs`, and `amscd` is modeled as a stateless **`Element`** implementing a uniform table of Core callbacks/hooks ([`ElementSpec` & `ElementHooks`](#3-the-element-hook-contract--adding-syntax-in-one-file-with-zero-core-edits)). Adding any new command, operator, environment, declaration, or sub-language requires **implementing one self-contained `Element` and registering it in a static package slice — touching zero lines of `parse::core`, scheduler, incremental B-tree engine, or `lsp` dispatcher**.

---

## 1. Forensic Audit of the Current Parse Subsystem

An audit of `crates/formula-core/src/` (`cst.rs`, `session.rs`, `mhchem/`, and the 45,250 lines of `semantic/`) identifies five structural defects that must be eliminated completely rather than patched incrementally.

### 1.1 Dual Parallel Mechanisms (`is_strict` Batch Path vs. Incremental `Session` Path)

Stage 2 currently runs **two divergent compilation mechanisms** side by side:

* **CST Destruction & Cache Bypass in Batch Mode**: `compile_cst_strict` (`src/semantic/lower.rs:296-336`) builds a `CstNode` tree via `parse_cst(latex)` and immediately flattens `CmdScope`, `MalformedScope`, `EnvRow`, and `EnvCell` back into flat tokens via `flatten_cst_for_strict` (`src/semantic/lower.rs:793-824`) and `flatten_strict_env_interior` (`src/semantic/env_grid.rs:3409-3440`). `RenderEngine::cache: SemanticCache` is `#[allow(dead_code)]` (`src/semantic/packages.rs:29-30`) and never used.
* **Duplicated Compilers & `ctx.is_strict()` Branching**: `LowerCtx` carries `engine: Option<&mut EngineState>` and `strict: Option<&mut StrictState>` (`src/semantic/lower.rs:870-871`), branching on `ctx.is_strict()` at 300+ sites. `src/semantic/env_grid.rs` (7,483 lines) contains two separate grid lowerers (`lower_grid_env` at lines `627..3380` vs. `lower_strict_grid_env` / `lower_strict_named_env` at lines `3513..7483`). `src/semantic/commands.rs` (19,745 lines) duplicates text-mode lowering (`lower_text_token` vs. `lower_strict_text_piece`) and environment expansion (`lower_streamed_begin_env`, `lower_strict_user_env_call`, `lower_session_expanded_user_env`, `lower_expanded_begin_env`).
* **Split Environment & Package State**: `Session` uses `MacroEnv` + `MacroReadSet` (`engine: None`) without package support (`physics`, `\require`, `autoload`, `setoptions`, `tagformat`, `mathtools` options, equation numbering), whereas `RenderEngine` uses `EngineState` (`engine: Some`) and short-circuits `probe_macro` / `probe_env` / `probe_color` (`src/semantic/lower.rs:1051-1097`) **without** recording `MacroReadSet` probes.

### 1.2 Stacked State Machines & String-Roundtrip Re-Lexing Cascades

* **Stacked Scope Automata**: `cst.rs` runs an `OpenScope` delimiter/environment stack machine (`parse_tokens_to_elements`, lines `987..1123`), and `semantic/lower.rs` runs a *second* group/alignment stack machine (`ExpandedGroupFrame` on `group_stack`, `StrictState::align_stack`, `TagScope::tag_stack`, `EnclosingBoundary` at lines `61-209, 1980-2152`).
* **Syntax Knowledge Leaked into Lexer & CST**: `lex_tokens` hardcodes `if word == "\\verb"` (`src/cst.rs:655`), and `cst.rs` hardcodes `env_accepts_opt_bracket`, `env_accepts_mand_brace`, `multlined` two-bracket, and `indentalign` three-bracket rules (`src/cst.rs:902-950, 1281-1341`), duplicating grammar logic from `env_grid.rs`. Meanwhile, every command handler in `commands.rs` must manually remember to call `attach_trailing_scripts` (30+ call sites) and `PendingInfix` is hardcoded into `ExpandedGroupFrame`.
* **300+ `reconstruct_text() -> lex_tokens() -> parse_cst()` Cascades**:
  * `lower_user_env` (`src/semantic/env_grid.rs:268-449`) serializes CST nodes back to a heap `String`, runs `lex_tokens`, substitutes tokens, re-serializes to `combined_src`, calls `parse_cst(&combined_src)`, lowers the synthetic tree, and post-patches byte offsets via `SynSpanMap`.
  * `array` column templates `>{...}`, `<{...}`, `@{...}` (`src/semantic/env_grid.rs:2329-2338`), `physics` expansions (`src/semantic/extra_pkgs.rs:2270-2310`), and `lower_text_fragment` (`src/semantic/packages.rs:177-216`) format TeX strings and invoke `lex_tokens` / `parse_cst`.
  * `mhchem` (`src/mhchem/mod.rs:232-282`) runs `mhchemParser` automata → `texify` TeX string serialization → 6 global `RegExp` string rewrites (`REPLACEMENTS`) → `lex_tokens` → Stage-2 re-parsing (4 stacked passes over intermediate strings, destroying character-level source spans).

### 1.3 Local-Edit Performance Cliffs (Prefix, Middle, Suffix & Unbalanced Live Typing)

1. **Unclosed-Delimiter Full-Relex Cliff on Suffix & Middle Live Typing (`src/cst.rs:2182-2228`)**:
   `reparse_sequence_with_reuse` aborts prefix/suffix reuse whenever `token_slice_balance(&mid_tokens).is_neutral()` is `false` or any sibling is `MalformedScope`, falling through to line `2228` (`let tokens = lex_tokens(next_interior)`). Typing `\frac{a` character-by-character at the end (or middle) of a 1,000-term formula **re-lexes and re-parses the entire formula from byte `0` on every keystroke**.
2. **Flat `Arc<[CstElement]>` $O(N)$ Copies & $O(|T|)$ Subtree Recounting (`src/cst.rs:2091-2220`)**:
   `Root` and long sequences use flat slices. Every top-level edit allocates `prefix_safe: Vec<bool>` of length $N + 1$, clones all $N$ elements, re-hashes all $N$ children, and runs `count_subtree_nodes(n)` ($O(|T|)$ full tree walk) on reused siblings. Stage 2 disables root memoization (`!is_root` at `src/semantic/lower.rs:524`), re-lowering all top-level items linearly on unbraced sums (`a_1 + ... + a_1000`).
3. **Whole-Environment Re-Lexing on `&` / `\\` Edits (`src/cst.rs:1967-2024`)**:
   Editing `&` or `\\` in row $r$ of an $M$-row `align` re-lexes and rebuilds **all** $M$ rows. An unclosed `{` inside cell `(0, 0)` swallows `&` and `\\` up to `\end{...}`, collapsing the entire matrix into one `MalformedScope`.
4. **Per-Keystroke Buffer & Tape Clones (`src/session.rs:250-283`)**:
   `Session::edit` allocates a fresh full-document `next_src: String` and clones the entire `Vec<FlatCmd>` (`prev_cmds`) on every keystroke, while `MacroReadSet` probes `BTreeMap<(ProbeSpace, String), Option<u128>>` with heap-allocated `String` keys.

### 1.4 Ownership Violations & Lossy Lowering Blocking Full-Featured LSP

* Grammar code directly mutates `TokenStream::rev_queue`, `LowerCtx`, `MacroEnv`, `EngineState`, `StrictState`, and `LowerBudget`.
* `CstNode` lacks syntax nodes for commands, arguments, scripts, infix fractions, `\left..\right`, definitions, or chemical sub-expressions; `SemanticNode` erases comments, control-word spellings (`\alpha` → `'α'`), `\newcommand`/`\def`/`\let`/`\definecolor`/`\newcolumntype` declarations, formal-to-actual argument mappings, and stops on `first_err` in strict mode.

---

## 2. Clean-Slate Target Architecture: Zero-Leak Core & Stateless Elements

### 2.1 Architectural Invariants (`INV-1` .. `INV-9`)

| Invariant | Mandate | Compile-Time / Structural Enforcement |
|---|---|---|
| **`INV-1` Single Pipeline, Zero Dual Mechanisms** | `render_latex*`, `render_document*`, `render_latex_segments`, `Session`, and `LspEngine` execute the **exact same** `CoreScheduler` pass producing one immutable `Arc<ParseSnapshot>`. `is_strict` does not exist; batch strictness is `ParseSnapshot::first_strict_error()`. | Single driver in `parse::core::scheduler`; legacy `StrictState` & dual grid/text lowerers deleted completely. |
| **`INV-2` Core is 100% Syntax-Agnostic** | `parse::core` knows **zero** TeX command names, **zero** environment header rules, **zero** package schemas, and **zero** domain enums (`Chem*`, `Proof*`, `Cd*`). Syntax nodes carry opaque `(ElementId, RoleTag)` pairs resolved via `&'static ElementSpec` vtables. | `parse::core` has zero imports from `parse::elements`; no `SyntaxKind` mega-enum listing language constructs. |
| **`INV-3` Core is Sole Owner, Scheduler & Event Source** | Only `parse::core` owns `TextBuffer`, `CoreCursor`, `SpliceStack`, `CoreScheduler` (including the universal Pratt `nud`/`led` binding-power loop), `GreenChunkTree`, `ParseCache`, `BindingEnv`, `BudgetLedger`, and `EventSink`. | Sealed `CoreHost` capability trait (`private::Sealed`); all Core state fields `pub(in crate::parse::core)`. |
| **`INV-4` Self-Contained Stateless Elements** | Every syntax construct (prefix command, postfix script, infix fraction, delimiter group, grid environment, macro/color/label declaration, verbatim span, or chemistry sub-grammar) is a `const ElementSpec` with pure `fn` hooks (`ElementHooks` + `ElementLspHooks`). Elements own **zero** mutable state, **zero** buffers, **zero** lexers, and **zero** state-machine stacks. | `#![forbid(unsafe_code)]`; CI AST audit forbids static state, `lex_*`, or recursive parse loops in `parse::elements`. |
| **`INV-5` Zero String Round-Trips & Zero Re-Lexing** | Macros, `\newenvironment`, `array` `>{...}`/`<{...}` templates, `\DeclarePairedDelimiter`, and `physics` splice pre-tokenized `Arc<[TemplateToken]>` frames onto `CoreCursor` with `ProvenanceSpan`s; `mhchem` emits events directly over cursor slices. | `AtomScanner` is private to `parse::core::lexer`; `reconstruct_text` is exposed only to external tests/formatting. |
| **`INV-6` Position-Independent Green B-Trees** | Every `GreenNode`, `GreenChunk`, `GreenToken`, `SemanticNode`, `RelDiagnostic`, and `RelSemToken` stores **only** parent-relative `u32` byte lengths/offsets and 128-bit Merkle hashes (`Hasher128`). | Zero absolute offsets anywhere in cached green structures ($O(1)$ prefix-shift immunity). |
| **`INV-7` $O(\log N + |\Delta|)$ Local Edits Across All Regimes** | Prefix, middle, suffix, unclosed-delimiter live typing, and grid row/cell edits run in $O(\log N + |\Delta|)$ via $B = 32$ Monoid B-Trees (`GreenChunkTree`), Right-Biased Dyck Horizon isolation, and `BodyStructure::Grid` row B-trees. | Enforced by deterministic `ParseStepStats` complexity gates & Callgrind CI limits. |
| **`INV-8` Extensible Namespace & $O(1)$ Epoch Firewall** | `BindingEnv` supports extensible `(NamespaceId, SymbolId)` bindings with opaque `BindingPayload` + `u128` content hashes. Cache verification short-circuits in **$O(1)$** via `env_hash128` when no bindings changed, and binary-searches `SymbolId(u32)` `CompactReadSet`s otherwise. | Automatic incremental cache invalidation + automatic LSP GotoDef/References/Rename for all Elements. |
| **`INV-9` Generic Element-Driven LSP** | `LspEngine` never switches on command names; it reads `GreenNode`, `SymbolTable`, `Diagnostic`s, declarative `SlotSpec`s, and dispatches optional `ElementLspHooks` by `ElementId`. | Adding a new `Element` automatically lights up all 16 LSP capabilities with zero edits to `src/lsp/`. |

### 2.2 Strict Ownership & Callback Topology

```mermaid
flowchart TB
    subgraph Kernel["1. Syntax-Agnostic Kernel (src/parse/core/) — CLOSED TO SYNTAX CHANGES"]
        BUF["TextBuffer (in-place UTF-8 replace_range)"]
        SCAN["AtomScanner + CoreCursor + Zero-Copy SpliceStack"]
        SCHED["CoreScheduler (Single Heap Work-Stack + Universal Pratt nud/led Loop)"]
        BTREE["GreenChunkTree (B=32 Monoid B-Tree + Right-Biased Dyck Horizon)"]
        ENV["BindingEnv + CompactReadSet (NamespaceId x SymbolId + O(1) env_hash128)"]
        SINK["Unified EventSink -> Immutable Arc&lt;ParseSnapshot&gt;"]
        BUF --> SCAN --> SCHED
        SCHED <--> BTREE
        SCHED <--> ENV
        SCHED --> SINK
    end

    subgraph Elements["2. Self-Contained Syntax Elements (src/parse/elements/) — ADD NEW SYNTAX HERE ONLY"]
        SPEC["const ElementSpec { id, meta, algebra, slots, hooks, lsp_hooks }"]
        HOOKS["ElementHooks: on_nud / on_led / on_resume / on_recover / on_lower"]
        LSPHOOKS["ElementLspHooks: on_complete / on_hover / on_code_actions / on_format / ..."]
        SPEC --> HOOKS
        SPEC --> LSPHOOKS
    end

    SCHED -- "Invokes pure fn(&mut dyn CoreHost, ...)" --> HOOKS
    HOOKS -- "Emits Slot/Bind/Diag events & returns ParseAction::Schedule(...)" --> SCHED

    SINK --> SNAP["Arc&lt;ParseSnapshot&gt;\n(GreenChunkTree + LoweredProgram + NodeSemanticIndex + SymbolTable + Diagnostics)"]

    subgraph Consumers["3. Generic Read-Only Consumers — CLOSED TO SYNTAX CHANGES"]
        OUT["Output Stage 3 (src/compose/, equations.rs, linebreak.rs)\nFrame -> Snapshot -> RenderTape (FCTP / FCGO)"]
        LSP["Generic LSP Engine (src/lsp/) & Server (crates/formula-lsp/)\nQueries ParseSnapshot + dispatches ElementSpec.lsp_hooks by ElementId"]
    end

    SNAP --> OUT
    SNAP --> LSP
    LSP -. "Reads const SlotSpec & calls optional ElementLspHooks" .-> LSPHOOKS
```

### 2.3 Eliminate-All-Leaks Matrix (Why Core Never Changes When Adding Syntax)

| Historical Leak in Current Repo | How the Zero-Leak Kernel Eliminates It |
|---|---|
| `lex_tokens` hardcoded `if word == "\\verb"` (`cst.rs:655`) | `AtomScanner` produces pure universal `LexAtom`s; `VerbElement` calls `host.scan_raw_until(RawScanRule::MatchedDelimiterChar)` inside `on_nud`. |
| `cst.rs` hardcoded `env_accepts_opt_bracket` & `env_accepts_mand_brace` (`cst.rs:902-950`) | Every environment `ElementSpec` declares its own `header_slots: &'static [SlotSpec]` and `body_structure: BodyStructure` (`Expr` vs. `Grid`). |
| 30+ manual `attach_trailing_scripts(...)` calls & hardcoded `PendingInfix` (`commands.rs`, `lower.rs`) | `CoreScheduler` runs a single universal **Pratt binding-power loop**: `^`, `_`, `'`, `\limits` are ordinary postfix `Element`s (`led_bp = 90`), and `\over`, `\choose`, `\fCenter` are ordinary infix `Element`s (`led_bp = 10`). |
| Global `NodeKind` / `SyntaxKind` enum needing new variants per feature | Nodes store `(ElementId(u16), RoleTag(u8))` indexing into `ElementRegistry` (`&'static ElementSpec`). Core treats `ElementId` as an opaque key. |
| Hardcoded `ProbeSpace::{Macro, Env, Color}` (`semantic/mod.rs:430`) | `BindingEnv` indexes `(NamespaceId(u8), SymbolId(u32))` with extensible namespaces and opaque `Arc<BindingPayload>` + `u128` hash. |
| LSP `match` statements over specific commands (`\ref`, `\color`, `\begin`) | `SlotSpec::domain` + `BindingEnv` references + `ElementLspHooks` drive completion, hover, navigation, rename, colors, refactorings, and formatting polymorphically by `ElementId`. |

### 2.4 Repository File Blueprint

```text
crates/
├── formula-core/src/
│   ├── parse/                          # Replaces src/cst.rs, src/semantic/, and src/mhchem/texify.rs
│   │   ├── mod.rs                      # Public ParseSnapshot, ParseSession, DocumentSession, EngineConfig
│   │   ├── element.rs                  # ElementId, ElementSpec, ElementHooks, ElementLspHooks, SlotSpec
│   │   ├── host.rs                     # Sealed CoreHost trait, ParseAction, ScheduleReq, ElementScratch
│   │   ├── snapshot.rs                 # ParseSnapshot, GreenNode, GreenChunk, RedCursor, LoweredProgram
│   │   ├── symbol.rs                   # NamespaceId, SymbolId, BindingPayload, DefRecord, RefRecord
│   │   ├── diagnostic.rs               # ErrorId, Diagnostic, DiagnosticSeverity, RelatedSpan, TextFix
│   │   ├── core/                       # SYNTAX-AGNOSTIC KERNEL (private internals, closed to syntax edits)
│   │   │   ├── mod.rs
│   │   │   ├── buffer.rs               # In-place TextBuffer (replace_range, zero full-string clone)
│   │   │   ├── lexer.rs                # Universal lossless AtomScanner (zero command hardcoding)
│   │   │   ├── cursor.rs               # CoreCursor + zero-copy SpliceFrame virtual stream
│   │   │   ├── dyck.rs                 # ElementAlgebra-driven Dyck monoid & Right-Biased Horizon
│   │   │   ├── incremental.rs          # B=32 GreenChunkTree split/join, prefix/mid/suffix/grid reparser
│   │   │   ├── env.rs                  # CoW BindingEnv, SymbolInterner, O(1) env_hash128 & CompactReadSet
│   │   │   ├── cache.rs                # Unified ParseCache (scope + GreenChunk memoization)
│   │   │   └── scheduler.rs            # CoreScheduler::drive (single work-stack + Pratt nud/led engine)
│   │   └── elements/                   # SELF-CONTAINED STATELESS SYNTAX ELEMENTS (1 module per package)
│   │       ├── mod.rs                  # PackageCatalog & compile-time ElementRegistry builder
│   │       ├── groups.rs               # BraceGroup `{...}`, CmdGroup `\begingroup`, LeftRight `\left..\right`
│   │       ├── scripts.rs              # Postfix `^`, `_`, `'`, `\limits`, `\nolimits`, `\prescript`
│   │       ├── fractions.rs            # Prefix `\frac`/`\genfrac` + Infix `\over`/`\choose`/`\atop`/`\above`
│   │       ├── radicals_accents.rs     # `\sqrt`, `\root..\of`, accents, `\overline`, `\overbrace`, arrows
│   │       ├── symbols_fonts.rs        # Symbol/operator tables, math alphabets, style & size switches
│   │       ├── boxes_colors.rs         # `\boxed`, `\colorbox`, `\bbox`, `\cancel`, `\enclose`, `\color`
│   │       ├── text.rs                 # `\text`, `\mbox`, `\parbox`, `textmacros`, `\verb`
│   │       ├── defs.rs                 # `\def`, `\newcommand`, `\let`, `\DeclareMathOperator`, `\definecolor`
│   │       ├── refs_tags.rs            # `\label`, `\ref`, `\eqref`, `\tag`, `\notag`, `\newtagform`
│   │       ├── grids.rs                # Unified `amsmath`, `array`, `colortbl`, `cases`, `empheq` elements
│   │       ├── mathtools.rs            # `\DeclarePairedDelimiter*`, colons, laps, `\Aboxed`, `\mathtoolsset`
│   │       ├── physics.rs              # Pre-tokenized `xparse` specs (`\qty`, `\dv`, `\pdv`, `\vb`, `\mqty`)
│   │       ├── mhchem.rs               # Direct-event `\ce`, `\cf`, `\pu`, `\bond` elements (zero texify/regex)
│   │       ├── bussproofs.rs           # `prooftree`, `\Axiom*`, `\*Inf*`, `\fCenter` infix element
│   │       ├── amscd.rs                # `CD` grid element & `@>>>` / `@VVV` arrow elements
│   │       └── pkg_control.rs          # `\require`, `\setOptions`, `noerrors`, `noundefined`, `html`, `action`
│   ├── lsp/                            # Generic zero-I/O LSP 3.17 query engine (dispatches via ElementId)
│   │   ├── mod.rs                      # LspEngine, WorkspaceDocument, PositionEncoding
│   │   ├── line_index.rs               # Incremental UTF-8 <-> UTF-16 / UTF-32 LineIndex
│   │   ├── completion.rs               # Generic SlotSpec + BindingEnv + ElementLspHooks::on_complete
│   │   ├── nav.rs                      # Generic BindingEnv DefId <-> RefId goto/refs/rename/linked-ranges
│   │   ├── hover.rs                    # Generic ElementMeta + expansion trace + NodeSemanticIndex SVG
│   │   ├── semantic_tokens.rs          # Full, range & B-tree chunk-delta semantic token encoder
│   │   ├── code_actions.rs             # Diagnostic::fixes + ElementLspHooks::on_code_actions
│   │   └── format.rs                   # Generic GreenNode trivia-preserving & Grid-aligning formatter
│   └── compose/                        # Stage 3: Fixed-point Frame layout (consumes ParseSnapshot)
└── formula-lsp/                        # Thin stdio / socket JSON-RPC 2.0 server binary
    ├── Cargo.toml
    └── src/main.rs
```

---

## 3. The `Element` Hook Contract — Adding Syntax in One File with Zero Core Edits

### 3.1 `ElementSpec`, `ElementAlgebra`, `SlotSpec`, `ElementHooks` & `ElementLspHooks`

Every syntax construct in `formula-core` implements this single self-contained specification:

```rust
// crates/formula-core/src/parse/element.rs

/// Opaque runtime/compile-time index into `ElementRegistry` (`0..N`).
/// Core treats `ElementId` as an opaque handle and never matches on specific values.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ElementId(pub u16);

/// Local sub-node or token role tag within an Element (`0..255`), interpreted only by that Element.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RoleTag(pub u8);

/// Complete static definition of one syntax construct.
pub struct ElementSpec {
    /// Human-readable debug/telemetry identifier (e.g. `"base::frac"`, `"mhchem::ce"`).
    pub debug_name: &'static str,
    /// Owning modular package (`"base"`, `"ams"`, `"mathtools"`, `"physics"`, `"mhchem"`, ...).
    pub package: &'static str,
    /// Lexical triggers that activate this element (`ControlWord("frac")`, `Punct(b'^')`, `Env("align")`, ...).
    pub triggers: &'static [TriggerPattern],
    /// Parse modes in which this element is active (`ModeMask::MATH`, `ModeMask::TEXT`, ...).
    pub active_modes: ModeMask,
    /// Algebraic participation in Core's Pratt operator loop, Dyck monoid, and incremental B-trees.
    pub algebra: ElementAlgebra,
    /// Declarative child/argument slot schema (drives automatic recovery, snippets, signatureHelp, completion).
    pub slots: &'static [SlotSpec],
    /// User-facing summary & documentation shown in `textDocument/hover` and `completionItem/resolve`.
    pub doc: ElementDoc,
    /// Core parse, recovery, and Stage-2->Stage-3 semantic projection callbacks.
    pub hooks: ElementHooks,
    /// Optional domain-specific LSP enrichment hooks (defaults to `ElementLspHooks::DEFAULT`).
    pub lsp: ElementLspHooks,
}

/// Declarative structural algebra read by `CoreScheduler` and `reparse_incremental`.
#[derive(Copy, Clone, Debug)]
pub struct ElementAlgebra {
    /// Prefix capability (`nud` in Pratt parsing).
    pub has_nud: bool,
    /// Postfix / infix binding power (`Some((left_bp, right_bp))` activates `on_led`, e.g. `^` = `(90, 91)`,
    /// `\over` = `(10, 10)`). `None` for pure prefix elements.
    pub led_bp: Option<(u8, u8)>,
    /// Participation in Core's incremental typed-Dyck monoid (`Neutral`, `Open(GroupKindId)`, `Close(GroupKindId)`).
    pub dyck: DyckContribution,
    /// Synchronization barriers emitted or respected by this element (`BarrierMask::CELL_AMP`, `ROW_BRK`, `MIDDLE`).
    pub barrier: BarrierMask,
    /// Container body organization (`BodyStructure::Atom`, `Sequence`, or `Grid { cell_sep, row_sep }` for B-tree rows).
    pub body_structure: BodyStructure,
    /// `true` if this element mutates `BindingEnv` (e.g. `\def`, `\newcommand`, `\definecolor`, `\require`),
    /// instructing `GreenChunk` to set `ChunkFlags::HAS_ENV_WRITE`.
    pub mutates_env: bool,
}

/// Declarative argument / header slot metadata shared by Parser Recovery AND LSP Tooling.
#[derive(Copy, Clone, Debug)]
pub struct SlotSpec {
    pub tag: RoleTag,
    pub label: &'static str,           // Shown in LSP SignatureHelp: e.g. "numerator", "color", "label"
    pub syntax: SlotSyntax,            // MandExpr, OptBracket, StarFlag, BracedIdent(NamespaceId), Dimen, KeyVal(&[KvKeySpec]), RawScan
    pub inner_mode: Option<ParseMode>, // e.g. `Some(ParseMode::Text)` for `\text{...}`
    pub sem_token: SemTokClass,        // Default semantic-token highlight class for this slot
}

/// Core lifecycle callbacks implemented by an `Element`.
/// Pure function pointers: zero captured state, zero heap allocation, zero Rust call-stack recursion.
#[derive(Copy, Clone)]
pub struct ElementHooks {
    /// Prefix parse entry (`\frac`, `{`, `\begin{align}`, `\newcommand`, `\ce`, ...).
    pub on_nud: Option<fn(host: &mut dyn CoreHost, site: TriggerSite) -> ParseAction>,
    /// Postfix / infix parse entry (`^`, `_`, `'`, `\limits`, `\over`, `\choose`, `\fCenter`, `@>>>`).
    pub on_led: Option<fn(host: &mut dyn CoreHost, lhs: NodeRef, site: TriggerSite) -> ParseAction>,
    /// Continuation invoked by `CoreScheduler` each time a scheduled child slot / sequence finishes.
    pub on_resume: Option<fn(host: &mut dyn CoreHost, scratch: ElementScratch, outcome: ChildOutcome) -> ParseAction>,
    /// Deterministic local error-recovery hook when EOF or an enclosing barrier interrupts incomplete input.
    /// Defaults to `default_slot_recover` (synthesizes `Placeholder` slots + `MissingArgFor` + `TextFix`).
    pub on_recover: fn(host: &mut dyn CoreHost, scratch: ElementScratch, abort: AbortReason) -> NodeRef,
    /// Pure projection from completed green child slots into Composition IR's `SemanticKind`
    /// (`None` for pure declarations such as `\newcommand` or `\definecolor` that emit zero visual boxes).
    pub on_lower: fn(ctx: &LowerView<'_>) -> Option<SemanticKind>,
}

/// Optional LSP enrichment callbacks (all defaulted so standard elements write ZERO LSP boilerplate).
#[derive(Copy, Clone)]
pub struct ElementLspHooks {
    /// Custom completion items inside a slot (e.g. color palette swatches, dynamic key-value values).
    pub on_complete: Option<fn(ctx: &LspSlotCtx<'_>, sink: &mut CompletionSink)>,
    /// Custom hover markdown sections appended before the automatic sub-expression SVG preview.
    pub on_hover: Option<fn(ctx: &LspNodeCtx<'_>, sink: &mut HoverSink)>,
    /// Element-specific refactorings (e.g. `{a \over b}` -> `\frac{a}{b}`, `\left..\right` wrapping).
    pub on_code_actions: Option<fn(ctx: &LspNodeCtx<'_>, sink: &mut CodeActionSink)>,
    /// Synchronized multi-cursor ranges (e.g. `\begin{name}` <-> `\end{name}`).
    pub on_linked_ranges: Option<fn(ctx: &LspNodeCtx<'_>) -> SmallVec<[ByteSpan; 3]>>,
    /// Native editor color-picker integration (`textDocument/documentColor`).
    pub on_document_color: Option<fn(ctx: &LspNodeCtx<'_>) -> Option<RgbaColor>>,
    /// Optional inline annotations (`textDocument/inlayHint`, e.g. resolved equation tag `-> (3)`).
    pub on_inlay_hints: Option<fn(ctx: &LspNodeCtx<'_>, sink: &mut InlayHintSink)>,
    /// Custom pretty-printing rule (defaults to lossless trivia-preserving pass; grids align `&` columns).
    pub on_format: Option<fn(ctx: &FormatNodeCtx<'_>, out: &mut FormatEmitter)>,
}
```

### 3.2 Sealed `CoreHost` Interface & `ParseAction` Scheduler Protocol

`CoreHost` is sealed (`private::Sealed`) so only `parse::core::scheduler::CoreDriver` implements it. An `Element` callback drives parsing exclusively by calling atomic `CoreHost` operations and returning `ParseAction`s to `CoreScheduler`:

```rust
// crates/formula-core/src/parse/host.rs

mod private {
    pub trait Sealed {}
}

pub trait CoreHost: private::Sealed {
    // ── 1. Cursor Inspection & Atomic Consumption (Core owns CoreCursor) ──
    fn mode(&self) -> ParseMode;
    fn element_id(&self) -> ElementId;
    fn peek_atom(&mut self, lookahead: usize) -> Option<LexAtomView<'_>>;
    fn skip_spaces_and_comments(&mut self);
    fn eat_atom(&mut self, role: RoleTag, sem_tok: SemTokClass) -> TokenRef;
    fn eat_if_punct(&mut self, byte: u8, role: RoleTag, sem_tok: SemTokClass) -> Option<TokenRef>;
    fn scan_raw_until(&mut self, rule: RawScanRule, role: RoleTag, sem_tok: SemTokClass) -> Result<RawSliceRef, DiagReport>;

    // ── 2. Structured Micro-Readers (Zero heap String round-trips) ──
    fn read_symbol_ident(&mut self, role: RoleTag, sem_tok: SemTokClass) -> Result<(SymbolId, RelSpan), DiagReport>;
    fn read_dimen(&mut self, allow_mu: bool, role: RoleTag) -> Result<(SemDim, RelSpan), DiagReport>;
    fn read_color(&mut self, role: RoleTag) -> Result<(PaintToken, RelSpan), DiagReport>;
    fn read_template_group(&mut self, param_arity: u8, role: RoleTag) -> Result<(Arc<[TemplateToken]>, RelSpan), DiagReport>;

    // ── 3. Extensible Scoped Binding & Package Configuration (Auto-tracks CompactReadSet) ──
    fn resolve_binding(&mut self, ns: NamespaceId, sym: SymbolId, ref_span: RelSpan) -> BindingLookup;
    fn define_binding(&mut self, decl: BindingDecl) -> DefId;
    fn option_value(&self, pkg: &'static str, key: &'static str) -> OptValView<'_>;
    fn set_option_scoped(&mut self, pkg: &str, key: &str, val: &str, span: RelSpan) -> Result<(), DiagReport>;
    fn activate_package(&mut self, pkg: &str, span: RelSpan) -> Result<(), DiagReport>;

    // ── 4. Node Construction, Scratch Storage & Multi-Error Diagnostics ──
    fn begin_node(&mut self, role: RoleTag) -> NodeBuilderId;
    fn attach_child(&mut self, builder: NodeBuilderId, slot_tag: RoleTag, child: NodeRef);
    fn attach_aux_data(&mut self, builder: NodeBuilderId, payload: AuxData) -> u32;
    fn finish_node(&mut self, builder: NodeBuilderId) -> NodeRef;
    fn emit_diagnostic(&mut self, diag: DiagReport);
}

/// Fixed 32-byte value-type continuation state passed back into `ElementHooks::on_resume`.
#[derive(Copy, Clone, Default)]
pub struct ElementScratch {
    pub builder: NodeBuilderId,
    pub step: u8,
    pub flags: u16,
    pub regs: [u32; 5],
}

/// Declarative scheduling command returned by `on_nud`, `on_led`, or `on_resume` to `CoreScheduler`.
pub enum ParseAction {
    /// Element completed; `CoreScheduler` attaches `NodeRef` and runs Pratt `led` check automatically.
    Complete(NodeRef),
    /// Element spliced a pre-tokenized `TemplateToken` stream onto `CoreCursor`; resume enclosing sequence.
    Spliced,
    /// Yield to `CoreScheduler` to parse `req` on the explicit heap stack, then call `on_resume`.
    Schedule {
        req: ScheduleReq,
        scratch: ElementScratch,
    },
}

pub enum ScheduleReq {
    /// Schedule a declarative slot from `ElementSpec::slots[slot_idx]` (automatic recovery & LSP tracking!).
    Slot { slot_idx: u8 },
    /// Schedule a sub-expression with Pratt minimum binding power `min_bp` and optional mode/barriers.
    Expr {
        slot_tag: RoleTag,
        min_bp: u8,
        mode: Option<ParseMode>,
        stop_barriers: BarrierMask,
        field_single_atom: bool, // `true` for TeX math field (`{...}` or single token), `false` for open sequence
    },
    /// Schedule a structured `BodyStructure::Grid` body with row-granular B-tree caching.
    GridBody {
        slot_tag: RoleTag,
        col_limit: Option<u16>,
        template_hooks: Option<u32>, // Slab handle for `array` `>{...}` / `<{...}` pre-tokenized templates
    },
    /// Push a zero-copy virtual macro/template expansion onto `CoreCursor`.
    Splice {
        def_id: DefId,
        call_span: RelSpan,
        template: Arc<[TemplateToken]>,
        args: SmallVec<[SplicedArg; 4]>,
    },
}
```

### 3.3 Proof by Code: How Diverse Constructs Fit One Uniform `Element` Shape

#### 1. Standard Prefix Command (`\frac{num}{den}`) — 45 Lines, Zero Boilerplate
```rust
// crates/formula-core/src/parse/elements/fractions.rs

const ROLE_ROOT: RoleTag = RoleTag(0);
const ROLE_CMD: RoleTag = RoleTag(1);
const ROLE_NUM: RoleTag = RoleTag(2);
const ROLE_DEN: RoleTag = RoleTag(3);

pub static ELEM_FRAC: ElementSpec = ElementSpec {
    debug_name: "base::frac",
    package: "base",
    triggers: &[
        TriggerPattern::ControlWord("frac"),
        TriggerPattern::ControlWord("dfrac"),
        TriggerPattern::ControlWord("tfrac"),
    ],
    active_modes: ModeMask::MATH,
    algebra: ElementAlgebra::PREFIX_ATOM,
    slots: &[
        SlotSpec::mand_math(ROLE_NUM, "numerator"),
        SlotSpec::mand_math(ROLE_DEN, "denominator"),
    ],
    doc: ElementDoc::new(r"\frac{num}{den}", "Generalized TeX fraction"),
    hooks: ElementHooks {
        on_nud: Some(frac_nud),
        on_led: None,
        on_resume: Some(frac_resume),
        on_recover: default_slot_recover, // Auto-inserts Placeholder + MissingArgFor + `{}` TextFix!
        on_lower: frac_lower,
    },
    lsp: ElementLspHooks::DEFAULT,        // Snippet `\frac{$1}{$2}`, SignatureHelp, Hover+SVG all automatic!
};

fn frac_nud(host: &mut dyn CoreHost, site: TriggerSite) -> ParseAction {
    let builder = host.begin_node(ROLE_ROOT);
    host.eat_atom(ROLE_CMD, SemTokClass::BuiltinCommand);
    ParseAction::Schedule {
        req: ScheduleReq::Slot { slot_idx: 0 },
        scratch: ElementScratch { builder, step: 0, flags: site.trigger_idx, regs: [0; 5] },
    }
}

fn frac_resume(host: &mut dyn CoreHost, mut st: ElementScratch, out: ChildOutcome) -> ParseAction {
    if st.step == 0 {
        host.attach_child(st.builder, ROLE_NUM, out.into_node());
        st.step = 1;
        ParseAction::Schedule { req: ScheduleReq::Slot { slot_idx: 1 }, scratch: st }
    } else {
        host.attach_child(st.builder, ROLE_DEN, out.into_node());
        ParseAction::Complete(host.finish_node(st.builder))
    }
}

fn frac_lower(view: &LowerView<'_>) -> Option<SemanticKind> {
    Some(SemanticKind::Frac {
        num: view.child_sem(ROLE_NUM),
        den: view.child_sem(ROLE_DEN),
        line_thickness: None,
        open_delim: None,
        close_delim: None,
        style_override: FracStyle::from_trigger_idx(view.trigger_idx()),
        align_num: ColPlacement::Mid,
    })
}
```

#### 2. Infix & Postfix Operator Elements (`\over` and `^` / `_`) — Driven by Core's Pratt Loop
```rust
// crates/formula-core/src/parse/elements/fractions.rs

pub static ELEM_INFIX_OVER: ElementSpec = ElementSpec {
    debug_name: "base::infix_over",
    package: "base",
    triggers: &[
        TriggerPattern::ControlWord("over"),
        TriggerPattern::ControlWord("atop"),
        TriggerPattern::ControlWord("choose"),
        TriggerPattern::ControlWord("brack"),
        TriggerPattern::ControlWord("brace"),
    ],
    active_modes: ModeMask::MATH,
    algebra: ElementAlgebra {
        has_nud: false,
        led_bp: Some((10, 10)), // Scope-wide infix binding power; Core passes preceding sequence as `lhs`!
        ..ElementAlgebra::NEUTRAL
    },
    slots: &[SlotSpec::mand_math(ROLE_DEN, "denominator")],
    doc: ElementDoc::new(r"{num \over den}", "Plain TeX infix generalized fraction"),
    hooks: ElementHooks {
        on_nud: None,
        on_led: Some(over_led),
        on_resume: Some(over_resume),
        on_recover: default_slot_recover,
        on_lower: over_lower,
    },
    lsp: ElementLspHooks {
        on_code_actions: Some(over_code_actions), // Offers `{a \over b}` -> `\frac{a}{b}` refactoring!
        ..ElementLspHooks::DEFAULT
    },
};
```

#### 3. Scoped Definitions & Cross-References (`\newcommand`, `\label`, `\ref`)
```rust
// crates/formula-core/src/parse/elements/refs_tags.rs

pub static ELEM_REF: ElementSpec = ElementSpec {
    debug_name: "ams::ref",
    package: "ams",
    triggers: &[
        TriggerPattern::ControlWord("ref"),
        TriggerPattern::ControlWord("eqref"),
        TriggerPattern::ControlWord("refeq"),
    ],
    active_modes: ModeMask::MATH | ModeMask::TEXT,
    algebra: ElementAlgebra::PREFIX_ATOM,
    slots: &[
        // `BracedIdent(NamespaceId::LABEL)` automatically powers LSP `\ref{|}` label completion!
        SlotSpec::braced_ident(ROLE_LABEL_KEY, "label", NamespaceId::LABEL, SemTokClass::LabelRef),
    ],
    doc: ElementDoc::new(r"\eqref{label}", "Cross-reference to a labeled equation"),
    hooks: ElementHooks {
        on_nud: Some(ref_nud),
        on_led: None,
        on_resume: None,
        on_recover: default_slot_recover,
        on_lower: ref_lower,
    },
    lsp: ElementLspHooks {
        on_inlay_hints: Some(ref_inlay_hint), // Shows resolved `-> (3)` inline hint in the editor!
        ..ElementLspHooks::DEFAULT
    },
};

fn ref_nud(host: &mut dyn CoreHost, site: TriggerSite) -> ParseAction {
    let builder = host.begin_node(ROLE_ROOT);
    host.eat_atom(ROLE_CMD, SemTokClass::BuiltinCommand);
    match host.read_symbol_ident(ROLE_LABEL_KEY, SemTokClass::LabelRef) {
        Ok((sym, span)) => {
            // Single call records CompactReadSet probe AND wires LSP GotoDef / FindRefs / Rename!
            let _ = host.resolve_binding(NamespaceId::LABEL, sym, span);
            host.attach_aux_data(builder, AuxData::LabelRef { sym, eq_style: site.trigger_idx > 0 });
        }
        Err(diag) => host.emit_diagnostic(diag),
    }
    ParseAction::Complete(host.finish_node(builder))
}
```
Similarly, `ELEM_NEWCOMMAND` (`algebra.mutates_env = true`, `on_lower: |_| None`) reads its target `\cs`, parameter count, optional default, and `host.read_template_group(arity, ROLE_BODY)` (recording `NamespaceId::MACRO_PARAM` bindings for `#1..#9`), and registers `host.define_binding(BindingDecl { ns: NamespaceId::CONTROL_SEQ, ... })`. Zero boxes are emitted to Stage 3, while `ParseSnapshot` retains the full `GreenNode` and `DefRecord` for LSP outline, hover, references, and rename.

#### 4. Structured Grid Environment (`\begin{array}[pos]{cols} ... \end{array}`)
```rust
// crates/formula-core/src/parse/elements/grids.rs

pub static ELEM_ENV_ARRAY: ElementSpec = ElementSpec {
    debug_name: "base::env_array",
    package: "base",
    triggers: &[
        TriggerPattern::Environment("array"),
        TriggerPattern::Environment("darray"),
    ],
    active_modes: ModeMask::MATH,
    algebra: ElementAlgebra {
        has_nud: true,
        led_bp: None,
        dyck: DyckContribution::Open(GroupKindId::ENV),
        barrier: BarrierMask::CELL_AMP | BarrierMask::ROW_BRK,
        // Instructs Core to maintain a B-tree of `RowNode`s & `CellNode`s for O(log M) row edits!
        body_structure: BodyStructure::Grid {
            cell_sep: BarrierMask::CELL_AMP,
            row_sep: BarrierMask::ROW_BRK,
        },
        mutates_env: false,
    },
    slots: &[
        // Replaces `cst.rs`'s hardcoded `env_accepts_opt_bracket` / `env_accepts_mand_brace`!
        SlotSpec::opt_bracket_ident(ROLE_VALIGN, "pos", &["t", "c", "b"]),
        SlotSpec::mand_preamble(ROLE_PREAMBLE, "cols"),
    ],
    doc: ElementDoc::new(r"\begin{array}[pos]{cols} ... \end{array}", "LaTeX tabular math array"),
    hooks: ElementHooks {
        on_nud: Some(array_nud),
        on_led: None,
        on_resume: Some(array_resume),
        on_recover: grid_env_recover,
        on_lower: array_lower,
    },
    lsp: ElementLspHooks {
        on_linked_ranges: Some(env_begin_end_linked_ranges), // Simultaneous `\begin{array}` <-> `\end{array}` edit
        on_format: Some(grid_align_columns_formatter),       // Aligns `&` columns while preserving `%` comments
        ..ElementLspHooks::DEFAULT
    },
};
```

#### 5. Custom Raw-Scan & Sub-Grammar Elements (`\verb` and `mhchem` `\ce`)
* **`ELEM_VERB` (`elements/text.rs`)**: Calls `host.scan_raw_until(RawScanRule::MatchedDelimiter { allow_newline: false }, ROLE_VERB_BODY, SemTokClass::Verbatim)` inside `on_nud` — zero `\verb` special-casing in `AtomScanner`.
* **`ELEM_CHEM_CE` (`elements/mhchem.rs`)**: Runs the precompiled `mhchem` state table (`machines_data.rs`) directly over the `{...}` `CoreCursor` window, emitting child nodes (`ROLE_SPECIES`, `ROLE_STOICH`, `ROLE_BOND`, `ROLE_ARROW`) and `SemanticKind` atoms (`Scripts`, `ExtArrow`, `Sym`) with exact 1-to-1 source byte spans — completely retiring `mhchem/texify.rs` string generation and all 6 `MhchemReplacements` regex passes.

#### 6. Adding Any Future Syntax in One File (End-to-End `siunitx` `\SI` Walkthrough)
```rust
// crates/formula-core/src/parse/elements/siunitx.rs  (NEW FILE — 0 edits to core/ or lsp/)

pub static ELEM_SI: ElementSpec = ElementSpec {
    debug_name: "siunitx::SI",
    package: "siunitx",
    triggers: &[TriggerPattern::ControlWord("SI"), TriggerPattern::ControlWord("qty")],
    active_modes: ModeMask::MATH | ModeMask::TEXT,
    algebra: ElementAlgebra::PREFIX_ATOM,
    slots: &[
        SlotSpec::opt_keyval(ROLE_OPTS, "options", SI_KV_SCHEMA),
        SlotSpec::mand_math(ROLE_NUM, "number"),
        SlotSpec::mand_math(ROLE_UNIT, "unit"),
    ],
    doc: ElementDoc::new(r"\SI[options]{number}{unit}", "Typeset physical quantity with SI unit"),
    hooks: ElementHooks {
        on_nud: Some(si_nud),
        on_led: None,
        on_resume: Some(si_resume),
        on_recover: default_slot_recover,
        on_lower: si_lower,
    },
    lsp: ElementLspHooks {
        on_hover: Some(si_unit_dimensional_hover),
        ..ElementLspHooks::DEFAULT
    },
};
```
Registering `&ELEM_SI` in `PKG_SIUNITX.elements` (`src/parse/elements/mod.rs`) is the **entire integration**. `parse::core`, `compose`, and `lsp` require **zero line changes**.

### 3.4 The Single Flat Scheduler & Pratt Loop (`CoreScheduler::drive`)

`parse::core::scheduler::CoreScheduler` is the **sole control-flow engine** in the parse subsystem. It executes on an explicit heap work stack (`Vec<WorkFrame>` integrated with `src/stack.rs`, capped at `MAX_NESTING = 800` and `BudgetLedger`):

```rust
// crates/formula-core/src/parse/core/scheduler.rs

impl CoreScheduler<'_> {
    pub fn drive(&mut self) -> Arc<ParseSnapshot> {
        self.frames.push(WorkFrame::ExprSeq {
            min_bp: 0,
            mode: ParseMode::Math,
            stop: BarrierMask::EOF,
            inc_cursor: self.inc_plan.root_cursor(),
        });

        while let Some(top) = self.frames.last_mut() {
            // 1. Central budget & nesting enforcement (sole resource governor).
            if let Err(diag) = self.host.budget.tick(self.frames.len()) {
                self.host.emit_diagnostic(diag);
                self.recover_to_barrier();
                continue;
            }

            // 2. O(1) / O(log N) incremental B-tree chunk & subtree cache probe!
            if let Some(reused_ref) = self.try_reuse_clean_chunk_or_node() {
                self.supply_child_to_top(ChildOutcome::Reused(reused_ref));
                continue;
            }

            // 3. Universal Pratt `nud` -> `led` & `ElementHooks::on_resume` dispatch:
            match self.step_frame() {
                FrameStep::Yield(req, elem_id, scratch) => {
                    self.enqueue_schedule_req(elem_id, req, scratch);
                }
                FrameStep::NodeReady(mut lhs, min_bp) => {
                    // Check if next atom triggers a postfix/infix Element (`^`, `_`, `'`, `\limits`, `\over`):
                    if let Some((led_elem, site, (l_bp, _))) = self.host.peek_led_trigger()
                        && l_bp > min_bp
                    {
                        let on_led = led_elem.hooks.on_led.expect("led_bp implies on_led");
                        let act = on_led(&mut self.host, lhs, site);
                        self.handle_parse_action(led_elem.id, act, min_bp);
                    } else {
                        self.append_or_return_expr(lhs);
                    }
                }
                FrameStep::PopFrame(outcome) => {
                    self.frames.pop();
                    self.supply_child_to_top(outcome);
                }
            }
        }

        self.host.seal_parse_snapshot()
    }
}
```

---

## 4. Unified `ParseSnapshot` — Single Source of Truth for `Output` and `LSP`

`CoreScheduler::drive` produces one immutable, thread-safe (`Send + Sync`) `Arc<ParseSnapshot>`:

```rust
// crates/formula-core/src/parse/snapshot.rs

#[derive(Clone, Debug)]
pub struct ParseSnapshot {
    /// Immutable UTF-8 source buffer of this formula.
    source: Arc<str>,
    /// Active element registry & package configuration used for this snapshot.
    registry: Arc<ElementRegistry>,
    /// Root of the position-independent lossless B-tree syntax DAG (`INV-6`).
    green_root: Arc<GreenNode>,
    /// Stage-2 lowered semantic program consumed directly by Stage-3 `Output`.
    program: LoweredProgram,
    /// Structural index mapping `GreenNode` spans/IDs to `Arc<SemanticNode>` subtrees
    /// (powers instant O(1) hover SVG math previews and structural refactorings).
    sem_index: Arc<NodeSemanticIndex>,
    /// Lexical symbol definitions, references, scopes, and macro expansion call hierarchy.
    symbols: Arc<SymbolTable>,
    /// Outgoing `BindingEnv` (propagates `\gdef`, `\require`, `\setOptions`, `\definecolor` across formulas).
    env_after: BindingEnv,
    /// Multi-error diagnostics ordered monotonically by evaluation sequence.
    diagnostics: Arc<[Diagnostic]>,
    /// Incremental reuse and rebuild counters for deterministic performance verification.
    stats: ParseStepStats,
}

#[derive(Clone, Debug)]
pub struct LoweredProgram {
    pub root: Arc<SemanticNode>,
    pub equation: Option<EquationEnvSpec>,
    pub tagging: TaggingSpec,
    pub exported_labels: Arc<[(SymbolId, RelSpan)]>,
    pub referenced_labels: Arc<[(SymbolId, RelSpan)]>,
}

impl ParseSnapshot {
    /// Exact strict-mode projection for `render_latex` and the 2,949-case MathJax testsuite:
    /// returns the first `DiagnosticSeverity::Error` emitted in TeX evaluation order.
    #[inline]
    pub fn first_strict_error(&self) -> Option<&Diagnostic> {
        self.diagnostics
            .iter()
            .find(|d| d.severity == DiagnosticSeverity::Error)
    }
}
```

### 4.1 Position-Independent `GreenNode` & $B = 32$ Monoid B-Tree (`GreenChunk`)

```rust
// crates/formula-core/src/parse/snapshot.rs

pub const CHUNK_MAX: usize = 32;
pub const CHUNK_MIN: usize = 16;

/// Lossless syntax node keyed by `(ElementId, RoleTag)` — zero absolute offsets, zero parent pointers!
pub struct GreenNode {
    pub element: ElementId,
    pub role: RoleTag,
    pub trigger_idx: u8,
    pub flags: NodeFlags,
    pub text_len: u32,
    pub subtree_nodes: u32,             // Cached count: eliminates O(|T|) `count_subtree_nodes` walks!
    pub hash128: u128,
    pub children: GreenChildren,
    pub local_diags: ThinArcSlice<RelDiagnostic>,
    pub local_sem_tokens: ThinArcSlice<RelSemToken>,
}

pub enum GreenChildren {
    Inline(Arc<[GreenChild]>),          // Used when child count <= 32
    BTree(Arc<GreenChunk>),             // Weight-balanced B-tree for long sequences & large Grid row lists
}

/// Internal Monoid B-Tree node summarizing algebraic & incremental invariants of its children.
pub struct GreenChunk {
    pub height: u8,
    pub flags: ChunkFlags,              // HAS_ENV_WRITE | HAS_LED_OP | HAS_UNCLOSED | HAS_ERROR
    pub seam: ChunkSeamSummary,         // Left/right token-merge & postfix/infix attachment bits
    pub text_len: u32,                  // Subtree byte span -> O(log N) offset descent
    pub subtree_nodes: u32,             // Subtree node count -> O(1) stats accounting
    pub hash128: u128,                  // Merkle hash -> O(1) equality & ParseCache chunk key
    pub dyck: CompactDyckSummary,       // Non-commutative typed-Dyck monoid normal form summary
    pub children: SmallVec<[GreenChild; CHUNK_MAX]>,
}
```

### 4.2 Extensible `BindingEnv`, `SymbolTable` & Rich `Diagnostic`s

```rust
// crates/formula-core/src/parse/symbol.rs

/// Extensible binding namespace identifier (`0..15` built-in, `16..255` available to future packages).
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NamespaceId(pub u8);

impl NamespaceId {
    pub const CONTROL_SEQ: Self = Self(0); // \def, \newcommand, \let, \DeclareMathOperator, active chars
    pub const ENVIRONMENT: Self = Self(1); // \newenvironment, \renewenvironment
    pub const LABEL: Self = Self(2);       // \label{...} <-> \ref{...}, \eqref{...}, \refeq{...}
    pub const COLOR: Self = Self(3);       // \definecolor{...} <-> \color, \textcolor, \cellcolor, \bbox
    pub const COLUMN_TYPE: Self = Self(4); // \newcolumntype{C}{...} <-> array preamble `C`
    pub const TAG_FORM: Self = Self(5);    // \newtagform{...} <-> \usetagform{...}
    pub const MACRO_PARAM: Self = Self(6); // Formal `#1..#9` slot <-> `#1..#9` occurrences in body
}

#[derive(Clone, Debug)]
pub struct DefRecord {
    pub id: DefId,
    pub ns: NamespaceId,
    pub symbol: SymbolId,
    pub defining_element: ElementId,
    pub name_span: ByteSpan,            // Identifier span for Rename & DocumentHighlight
    pub decl_span: ByteSpan,            // Full declaration span for Hover, Outline & Folding
    pub visibility_scope: ScopeId,      // Group scope ID or ScopeId::GLOBAL
    pub payload: Arc<BindingPayload>,   // Pre-tokenized TemplateTokens, PaintToken, TagForm, or Custom
    pub payload_hash128: u128,
}

#[derive(Clone, Debug)]
pub struct RefRecord {
    pub id: RefId,
    pub ns: NamespaceId,
    pub symbol: SymbolId,
    pub name_span: ByteSpan,
    pub target: ResolvedTarget,         // UserDef(DefId) | Builtin(ElementId) | DocLabel(...) | Unresolved(...)
    pub expansion: Option<ExpansionId>, // Non-None when expanded inside a macro/environment call
}
```

Every `Diagnostic` unifies batch strict errors and live editor diagnostics into one structure carrying `(id: ErrorId, severity: DiagnosticSeverity, span: ByteSpan, strict_offset: u32, message: String, related: Arc<[RelatedSpan]>, fixes: Arc<[TextFix]>)`.

---

## 5. Sublinear Local-Edit Engine (Prefix, Middle, Suffix, Unbalanced & Grid)

### 5.1 Eliminating Per-Keystroke Allocations (`TextBuffer` & Ping-Pong `RenderTape`)

1. **In-Place `TextBuffer`**: Because `GreenChunk` stores exact `text_len` and `ChunkSeamSummary`, `reparse_incremental` never requires `&prev_src`. `TextBuffer::edit` mutates its single `String` storage via `buf.replace_range(del, insert)`, achieving $O(1)$ amortized tail appends and zero full-document allocations.
2. **Double-Buffered `RenderTape`**: `Session` maintains `tape_curr` and `tape_prev`, emitting into `tape_curr` via `Snapshot::emit_tape_into`, computing `TapeDiff::between(tape_prev.cmds(), tape_curr.cmds())`, and swapping buffers in $O(1)$ with zero `Vec<FlatCmd>` clones.

### 5.2 Unified Multi-Regime Incremental Reparser (`reparse_incremental`)

`parse::core::incremental::reparse_incremental` handles all local-edit patterns in $O(\log N + |\Delta|)$:

```rust
// crates/formula-core/src/parse/core/incremental.rs

pub fn reparse_incremental(
    prev_root: &Arc<GreenNode>,
    next_src: &str,
    del: Range<usize>,
    ins_len: usize,
    config: &Arc<EngineConfig>,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
) -> Arc<ParseSnapshot> {
    // 1. O(log N) descent along `GreenChunk::text_len` prefix sums to the innermost container
    //    node whose opening/closing tokens strictly enclose `del` without boundary-escape hazards.
    let zipper = descend_to_innermost_container(prev_root, next_src, &del, ins_len);

    // 2. O(log N) B-tree split of the container's `GreenChunkTree` around `del`:
    //    `(left_chunks, dirty_old_slice, right_chunks)`.
    //    Expands `dirty_range` by at most 1 leaf item left/right if `ChunkSeamSummary` flags:
    //      - lexical coalescing (`\alp` + `ha`, whitespace run, `$$`, unclosed `%` line comment), or
    //      - operator attachment (`led_bp.is_some()` on right seam, e.g. appending `^2` or `\over`).
    let window = split_btree_with_seam_horizon(&zipper.container, next_src, &del, ins_len);

    // 3. Scan ONLY the dirty byte window `&next_src[window.next_byte_range]` -> O(|Δ|)!
    let dirty_atoms = AtomScanner::scan_slice(&next_src[window.next_byte_range.clone()]);
    let dirty_dyck = evaluate_element_dyck(&dirty_atoms, &config.registry);

    // 4. Algebraic recombination by `dirty_dyck` & container `BodyStructure`:
    match plan_recombination(&zipper.container, &window, &dirty_dyck) {
        // Regime 1 — Balanced Prefix / Middle / Suffix Edit:
        //   `dirty_dyck` is neutral (`closes = [], opens = []`) and crosses no enclosing barrier.
        //   Parse `dirty_atoms`, B-tree join `(left_chunks, new_mid_chunks, right_chunks)` in O(log N).
        Recomb::BalancedWindow => {
            reparse_window_and_zip(zipper, window, &dirty_atoms, next_src, config, env_in, cache)
        }

        // Regime 2 — Right-Biased Unclosed-Opener Horizon (Suffix & Live Typing Fix!):
        //   `dirty_dyck` is `Reduced { closes: [], opens: [+o_1 .. +o_k] }` (`k >= 1`) and
        //   `window.right_chunks` is empty (or bounded by a synchronizing barrier `&`, `\\`, `\end`).
        //   INVARIANT: Because `closes` is empty, `dirty_atoms` closes ZERO openers in `left_chunks`.
        //   Every completed chunk/node in `left_chunks` before `window.next_byte_range.start` is
        //   100% history-independently identical to a cold parse and is reused with ZERO re-lexing!
        Recomb::RightBiasedUnclosedHorizon => {
            reparse_unclosed_horizon_and_zip(zipper, window, &dirty_atoms, next_src, config, env_in, cache)
        }

        // Regime 3 — Row-Granular `BodyStructure::Grid` Edit:
        //   Edit inserted/deleted `&` or `\\` inside row `r` of an M-row grid while `{...}` and
        //   `\begin..\end` balance is neutral. Split the grid's row B-tree at `r`, reparse ONLY
        //   affected row(s), and reuse rows `0..r` and `(r+1)..M` in O(log M)!
        Recomb::GridRowSlice => {
            reparse_grid_rows_and_zip(zipper, window, &dirty_atoms, next_src, config, env_in, cache)
        }

        // Regime 4 — Delimiter Deleted/Crossed Current Scope Boundary:
        //   Ascend one container in `zipper` and re-split at parent level (still reusing all
        //   untouched exterior B-tree chunks in O(log N)).
        Recomb::AscendOneContainer => {
            ascend_and_retry(zipper, next_src, del, ins_len, config, env_in, cache)
        }
    }
}
```

### 5.3 Chunk-Level Stage-2 Memoization, Cell Synchronization & $O(1)$ Epoch Firewall

1. **Chunk-Level Lowering Reuse on Unbraced Flat Sequences**:
   `ParseCache` caches lowered `Arc<[SemanticItem]>` slices for internal `GreenChunk`s (`!chunk.flags.intersects(HAS_ENV_WRITE | HAS_LED_OP)`), not just braced `{...}` scopes. Editing `a_500` in an unbraced 2,000-term sum `a_1 + a_2 + ... + a_2000` re-lowers **at most 1 leaf chunk ($\le 32$ items)** and reuses all remaining chunks in $O(\log N)$.
2. **TeX Cell-Boundary Synchronization (`BarrierMask::CELL_AMP | ROW_BRK`)**:
   Per `tex.web` §1127, `&`, `\\`, `\cr`, and `\end{...}` act as synchronizing barriers for unclosed inner `{` groups inside `BodyStructure::Grid` cells: an unclosed `{` in cell `(10, 1)` emits its diagnostic + `TextFix` at the cell boundary and auto-closes locally, preserving 100% cache hits on all other 59 cells of a $20 \times 3$ `align`.
3. **$O(1)$ `BindingEnv::env_hash128` Witness + `SymbolId` `CompactReadSet`**:
   Every `CachedSubtree` stores `last_verified_env_hash128: Cell<u128>` alongside `CompactReadSet` (`SmallVec<[(NamespaceId, SymbolId, Option<u128>); 4]>`). When no macro/env/color definitions changed (99.9% of edits), cache validation costs **one `u128` equality check ($O(1)$)**; when a binding changes, `CompactReadSet` checks sorted 32-bit `SymbolId`s with zero string allocations.
4. **Multi-Formula `DocumentSession` Early-Cutoff DAG**:
   In multi-formula documents, editing formula $k$ halts cross-formula propagation in **$O(1)$** whenever `(env_after.env_hash128(), eq_count_delta, exported_labels)` are unchanged; if `\gdef` or equation numbering shifts, only downstream formulas whose `CompactReadSet` or `referenced_labels` intersect the changed `SymbolId`s update.

### 5.4 Complexity Comparison Across All Local-Edit Scenarios

| Edit Regime | Workload (`N` terms, `M` rows) | Legacy Pipeline | Zero-Leak Blueprint |
|---|---|---|---|
| **Prefix edit (前部编辑)** | Insert `x_0 + ` at byte `0` of `N = 2,000` unbraced sum | $O(N)$ slice clone + $O(N)$ re-lower + string probes | **$O(\log N)$** B-tree spine + **$O(1)$** `env_hash128` hits |
| **Middle edit — scoped (中部括号内)** | Edit `x_{500}` inside `{...}` | $O(d + |\text{scope}|)$ + full `String` & `Vec<FlatCmd>` copies | **$O(\log N + |\text{scope}|)$**, `0` buffer/tape clones |
| **Middle edit — flat (无括号长公式中部)** | Edit `a_500` in `a_1 + ... + a_2000` | $O(N)$ full root re-lower | **$O(\log N + B)$** ($B \le 32$ items in 1 leaf chunk) |
| **Suffix edit — balanced (尾部常规输入)** | Append `+ z` at end of `N = 2,000` formula | $O(N)$ root array copy + $O(N)$ re-lower | **$O(\log N)$** rightmost leaf chunk update |
| **Suffix edit — unclosed typing (尾部流式 `\frac{x`)** | Type `\frac{\sqrt{x + ` keystroke-by-keystroke at tail | **$O(N)$ full re-lex & re-parse every keystroke** | **$O(\log N + |\text{open tail}|)$** (Right-Biased Horizon) |
| **Grid row/cell edit (矩阵增删 `&` / `\\` / `{`)** | Split row 25 or type `{` in cell `(25, 1)` of $50 \times 4$ `align` | **$O(M \cdot C)$ whole-environment re-lex & rebuild** | **$O(\log M + |\text{row}|)$** row B-tree + cell barrier |
| **Definition edit (局部修改 `\newcommand`)** | Edit `\foo` body used in 2 of 200 chunks | Root re-lower + string-map probes on all scopes | Re-lowers **only the 2 dependent chunks** via `SymbolId` |
| **Document edit (`DocumentSession`)** | Edit formula #12 of 300 in Markdown file | Batch re-compiles all 300 formulas | Re-parses **only formula #12** ($O(1)$ early cutoff) |

---

## 6. Full-Featured Generic LSP Engine (`formula_core::lsp` & `formula-lsp`)

`formula_core::lsp::LspEngine` is a pure, zero-I/O query layer over `DocumentSession` + `ParseSnapshot` + `Snapshot` (compiled once for both native `crates/formula-lsp` stdio/socket servers and `formula-core-wasm` browser editors). **It contains zero hardcoded command names**: every capability derives generically from `GreenNode`, `SlotSpec`, `SymbolTable`, `Diagnostic`, `NodeSemanticIndex`, and `ElementSpec::lsp`.

### 6.1 Generic Dispatch Across All 16 LSP 3.17 Capabilities

1. **Incremental Sync (`didOpen`, `didChange`, `didClose`)**: `LineIndex` maps negotiated `UTF-8` / `UTF-16` / `UTF-32` LSP positions in $O(\log L)$ to UTF-8 byte `Edit`s applied directly to `DocumentSession`.
2. **Multi-Error Push & Pull Diagnostics (`publishDiagnostics`, `textDocument/diagnostic`)**: Streams all `Diagnostic`s across the document (never halting at error #1), including `RelatedSpan`s (unclosed delimiter opener, duplicate label origin, macro expansion call stack) and pull-diagnostic `resultId = green_root.hash128`.
3. **Context-Exact Completion (`textDocument/completion`)**:
   * Finds `(GreenNode, enclosing SlotSpec)` at cursor via `RedCursor` in $O(\log N)$:
     * `SlotSyntax::BracedIdent(ns)` → completes all in-scope `DefRecord`s in `ns` (e.g. `NamespaceId::LABEL` with rendered `(3)` equation number; `NamespaceId::ENVIRONMENT` with matching open `\begin{name}` ranked #1 on `\end{|}`) + static `ElementRegistry` entries in `ns`!
     * `SlotSyntax::KeyVal(schema)` → completes unused option keys and typed enum values from `schema`!
     * General expression position → completes in-scope `BindingEnv` macros + active/autoload `ElementSpec`s matching `cursor.mode()`, generating LSP snippet tabstops (`\frac{$1}{$2}`) automatically from `ElementSpec::slots`, and attaching `additionalTextEdits` (`\require{pkg}`) when selecting an unloaded package element!
   * Invokes `element.lsp.on_complete` if registered for domain extras (e.g., color swatches).
4. **Signature Help (`textDocument/signatureHelp`)**: Reads the enclosing `GreenNode`'s `ElementSpec::slots` (or `DefRecord` parameter signature for user macros/environments) and highlights `activeParameter` matching the `RoleTag` containing the cursor.
5. **Rich Hover with Macro Expansion Trace & Live Sub-Expression SVG (`textDocument/hover`)**:
   * Formats `ElementSpec::doc` (package badge, signature, Unicode codepoint, TeX atom spacing class) or `DefRecord` definition + 1-step & full expansion trace from `ExpansionRecord`;
   * Invokes optional `element.lsp.on_hover` (e.g. `mhchem` stoichiometry summary, evaluated `SemDim` in `em`/`pt`/`mu`);
   * Looks up the hovered `GreenNode` in `ParseSnapshot::sem_index()`, composes its cached `Arc<SemanticNode>` into a mini `Snapshot`, and embeds an **instant inline `data:image/svg+xml` preview** via `formula_core::svg::to_svg`!
6. **Go to Definition & Declaration (`definition`, `declaration`)**: Resolves any `RefRecord` under the cursor in **any** `NamespaceId` (`CONTROL_SEQ`, `ENVIRONMENT`, `LABEL`, `COLOR`, `COLUMN_TYPE`, `TAG_FORM`, `MACRO_PARAM` `#1..#9`) directly to `DefRecord::name_span` (intra-formula or cross-formula in `DocumentSession`), plus matching `\begin` ↔ `\end` tags.
7. **Lexically Scoped Find References (`references`)**: Queries `SymbolTable` for all `RefRecord`s bound to `DefId`, respecting `{...}` and `\begingroup...\endgroup` shadowing vs. `\global`/`\gdef`.
8. **Collision-Checked Scoped Rename (`prepareRename`, `rename`)**: Renames `DefRecord::name_span` and all bound `RefRecord::name_span`s across `DocumentSession` for any user-defined namespace (`\foo`, user env, `\label`, `\definecolor`, `\newcolumntype`, `\newtagform`), rejecting built-in primitives and checking for lexical capture collisions.
9. **Chunk-Delta Semantic Tokens (`semanticTokens/{full, range, full/delta}`)**: Streams 22 contextual token classes + modifiers (`declaration`, `readonly`, `defaultLibrary`, `expanded`) from `GreenNode::local_sem_tokens`, diffing unchanged B-tree `GreenChunk::hash128` nodes to emit minimal `SemanticTokensDelta` edits in $O(\log N + |\Delta|)$.
10. **Hierarchical Document & Workspace Symbols (`documentSymbol`, `workspace/symbol`)**: Projects `DefRecord` declarations, `BodyStructure::Grid` / display environments, and numbered/labeled equation rows into a nested symbol outline.
11. **Quick-Fixes & Structural Code Actions (`textDocument/codeAction`)**: Surfaces `Diagnostic::fixes` (insert missing `}` / `\right.` / `\end{env}`, insert `\require{pkg}`, Levenshtein typo fix `\alpa` → `\alpha`) plus `element.lsp.on_code_actions` (*Convert `{a \over b}` to `\frac{a}{b}`*, *Wrap selection in `\left( ... \right)`*, *Extract selection to `\newcommand`*).
12. **Lossless Grid-Aligning Formatter (`formatting`, `rangeFormatting`)**: Walks `GreenNode` preserving 100% of `%` comments and `\verb` spans while aligning `&` columns and `\\` row indentation across `BodyStructure::Grid` elements (with optional `element.lsp.on_format` override).
13. **Folding Ranges (`foldingRange`)**: Folds multi-line `DyckContribution::Open` groups (`\begin..\end`, `{...}`) and contiguous `%` comment blocks.
14. **Smart Structural Selection Ranges (`selectionRange`)**: Expands `RedCursor` parent chain cleanly: `Token` → `Slot` → `Element` → `Script`/`Infix` → `Cell` → `Row` → `Environment` → `Root`.
15. **Document Highlights & Simultaneous Linked Editing (`documentHighlight`, `linkedEditingRange`)**: Highlights all lexical references or matching `\left..\middle..\right` delimiters; `element.lsp.on_linked_ranges` on environments links `\begin{env}` and `\end{env}` identifier spans for live simultaneous editing.
16. **Color Picker Swatches & Inlay Hints (`documentColor`, `colorPresentation`, `inlayHint`)**: `on_document_color` exposes color pickers on `\color`, `\definecolor`, `\textcolor`, `\cellcolor`, `\bbox`; `on_inlay_hints` displays resolved equation tags (`\label{eq:1}` `→ (1)`) and implicit unbraced argument grouping (`\frac 1 2`).

---

## 7. Static Guardrails, Clean Migration Roadmap & Verification Gates

### 7.1 Compile-Time & Automated CI Architecture Guardrails

1. **Module & Trait Firewall**:
   * `CoreHost` is sealed (`private::Sealed`); `parse::core::*` modules are `pub(in crate::parse::core)`.
   * `parse::core` and `lsp` are forbidden from importing `parse::elements::*` concrete modules (depending solely on `ElementSpec` / `ElementRegistry` trait & vtable types).
2. **CI Architecture Audit Test (`crates/formula-core/tests/architecture_audit.rs`)**:
   * Fails CI if any file under `src/parse/elements/` contains `unsafe`, mutable `static` / `OnceLock` / `LazyLock` / `thread_local!`, `lex_`, `reconstruct_text`, `is_strict`, `SynSpanMap`, or recursive parser loops.
   * Fails CI if any file under `src/parse/core/` or `src/lsp/` contains literal TeX command name branches (`"\\frac"`, `"\\begin"`, `"\\verb"`, `"\\over"`, `"\\ce"`, `"align"`, `"array"`).
   * Auto-verifies every registered `ElementSpec` in `ElementRegistry`: checks trigger uniqueness per package priority, exercises `on_recover` on truncated prefixes (live-typing fuzz smoke check), and verifies non-empty `ElementDoc` + valid `SlotSpec` LSP snippet/signature generation.

### 7.2 Five-Phase Clean-Cut Implementation Roadmap

| Phase | Deliverables | Legacy Mechanisms Deleted Cleanly |
|---|---|---|
| **Phase 1: Syntax-Agnostic `parse::core` Kernel & `GreenChunkTree`** | Land `element.rs`, `host.rs`, `snapshot.rs`, `symbol.rs`, `diagnostic.rs`, and `parse/core/{buffer, lexer, cursor, dyck, incremental, env, cache, scheduler}.rs` with in-place `TextBuffer`, ping-pong `RenderTape`, $B=32$ `GreenChunkTree`, Right-Biased Dyck Horizon, Pratt `nud`/`led` scheduler, zero-copy `SpliceFrame`, and $O(1)$ `env_hash128` firewall. | Deletes `src/cst.rs` (2,702 lines) and per-keystroke `String`/`Vec<FlatCmd>` clones in `src/session.rs`. |
| **Phase 2: Core TeX & `amsmath` Elements (`parse::elements`)** | Implement `groups`, `scripts`, `fractions`, `radicals_accents`, `symbols_fonts`, `boxes_colors`, `text` (including `VerbElement`), `defs`, `refs_tags`, and unified `grids` (`BodyStructure::Grid`) as pure `ElementSpec`s. | Deletes `StrictState`, `flatten_cst_for_strict`, `flatten_strict_env_interior`, `SynSpanMap`, and both split lowerers in `lower.rs`, `commands.rs`, `env_grid.rs`, `packages.rs`. |
| **Phase 3: Extension Elements & Direct-Event `mhchem`** | Migrate `mathtools`, `physics`, `bussproofs`, `amscd`, `pkg_control`, and direct-event `mhchem` (`\ce`, `\pu`, `\bond`) onto `ElementSpec` + `DocumentSession`. Wire `render_latex*` to `ParseSnapshot::first_strict_error()`. | Deletes `src/semantic/*` completely (~15,000+ net lines removed vs. legacy dual paths) and deletes `src/mhchem/texify.rs` + regex `REPLACEMENTS`. |
| **Phase 4: Generic `formula_core::lsp` Query Engine** | Land `src/lsp/{mod, line_index, completion, nav, hover, semantic_tokens, code_actions, format}.rs` + `ElementLspHooks` across elements + WASM/FFI editor bindings. | Zero duplicate parser or symbol tables; 100% single `ParseSnapshot` source of truth. |
| **Phase 5: `crates/formula-lsp` Server Binary & Fuzz Gates** | Land `crates/formula-lsp` (`stdio`/TCP JSON-RPC 2.0 server) and `fuzz/fuzz_targets/parse_element_incremental_lsp.rs` testing arbitrary local-edit sequences + all 16 LSP queries at every keystroke. | Full production sign-off across native & web hosts. |

### 7.3 Hard Quantitative Acceptance Gates

* **100% Output & Testsuite Equivalence**: All 2,949 MathJax 4.1.3 input suite cases, 882 XeTeX golden layout tests (`tests/layout.rs`), 152 SVG render snapshots, and all 5 platform SDK test suites (Apple, Android, Windows C++, Windows .NET, Web) pass bit-for-bit, within CI's `--callgrind-limits='ir=1%'` gate.
* **50,000-Step Cold vs. Incremental Differential Equivalence**: Across randomized prefix, middle, suffix, undo/redo, macro-redefinition, and unclosed-delimiter edit traces, incremental `ParseSnapshot` equals cold `parse` bit-for-bit on `RenderTape` (`FCTP`), `Diagnostic`s, `SymbolTable`, and `SemanticTokens`.
* **Sublinear Local-Edit Complexity Gates**:
  * Typing 50 characters inside an unclosed `\frac{\sqrt{...` at the tail of a 1,000-term formula re-lexes `0` bytes of `LeftUnchangedTree` and rebuilds `<= 2` leaf chunks per keystroke.
  * Editing `a_500` in an unbraced 2,000-term sum `a_1 + ... + a_2000` re-lowers `<= 32` items (1 leaf chunk) with $O(1)$ `env_hash128` hits on all sibling chunks.
  * Editing or typing an unclosed `{` in cell `(25, 1)` of a $50 \times 4$ `align` reuses `>= 49` rows and `>= 199` cells.
  * Steady-state `Session::edit` performs `0` full-source string copies and `0` `Vec<FlatCmd>` heap allocations.
