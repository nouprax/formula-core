# Unified Parse & LSP Architecture: Zero-Leak Core & Element-Hook Blueprint

Status: **code-level architectural blueprint** unifying Stage 1 (`src/cst.rs`), Stage 2 (`src/semantic/`), and `mhchem` splicing (`src/mhchem/`) into a single **Syntax-Agnostic Parse Kernel (`parse::core`) + Self-Contained Stateless Syntax Elements (`parse::elements`)**.

One unified parser — compiled **once** per element (`1×` WASM codegen) over a single [`FullBuilder`](#23-single-path-fullbuilder--transactional-host-sandboxing-zero-dual-path-drift) (`parse_full` for cold parses, `edit_parsed_formula` for incremental edits, with zero oneshot `BatchSink` / `parse_batch` shadow pipeline) — serves as the **sole source of truth** for:

1. **Output (`src/compose/`, `equations.rs`, `linebreak.rs`, `render.rs`, `session.rs`)**: Deterministic `Q16.16` TeX Appendix G layout, equation numbering, Knuth-Plass line breaking, `RenderTape` (`FCTP`), `ShapeOutlines` (`FCGO`), and `noerrors` recovery (`IR_VERSION = 1`, [docs/ir.md](ir.md)).
2. **Full-Featured Editor & LSP (`src/lsp/` & `crates/formula-lsp`)**: Multi-error diagnostics with quick-fixes, semantic tokens (`full` / `range` / `delta`), lexical go-to-definition, find-references, safe scoped rename, context-exact completion, signature help, macro-expansion + live SVG hover previews, document/workspace outline, structural selection/folding/linked-editing spans, color swatches, inline hints, and lossless grid-aligning formatting across native stdio servers and WebAssembly/FFI hosts.

**Open-Closed Extensibility Guarantee**: `parse::core` and `src/lsp/` are **100% syntax-agnostic and closed to modification**. Every grammatical construct in TeX, MathJax 4.1.3, and `amsmath` (`mathtools`, `physics`, `mhchem`, `bussproofs`, `amscd`, `cases`, `empheq`, `colortbl`, ...) is a self-contained static **`ElementSpec`** implementing Core callbacks/hooks ([§3](#3-the-element-hook-contract--adding-syntax-in-one-file-with-zero-core-edits)). Adding a new command, operator, environment, style switch, or declaration touches **one `Element` module + one static package slice (`0` lines in `parse::core`, `compose`, or `lsp`)**.

---

## 1. Forensic Audit of the Current Parse Subsystem (`main` @ `15bb83e`)

An audit of `crates/formula-core/src/` (`cst.rs`, `session.rs`, `mhchem/`, and the 45,250 lines of `semantic/`) identifies five structural defects that motivate a clean-cut unification.

### 1.1 Dual Parallel Mechanisms (`is_strict` Batch Path vs. Incremental `Session` Path)

Stage 2 currently maintains **two parallel lowering mechanisms** side by side:

* **CST Flattening & Cache Bypass in Batch Mode**: `compile_cst_strict` (`src/semantic/lower.rs:296-336`) builds an `Arc<CstNode>` tree via `parse_cst(latex)` (paying full allocation and 128-bit Merkle hashing costs) and immediately flattens `CmdScope`, `MalformedScope`, `EnvRow`, and `EnvCell` back into flat tokens via `flatten_cst_for_strict` (`src/semantic/lower.rs:793-824`) and `flatten_strict_env_interior` (`src/semantic/env_grid.rs:3409-3440`). `RenderEngine::cache: SemanticCache` is `#[allow(dead_code)]` (`src/semantic/packages.rs:29-30`) and never probed.
* **Duplicated Lowerers & `208` `ctx.is_strict()` Branches**: `LowerCtx` carries `engine: Option<&mut EngineState>` and `strict: Option<&mut StrictState>` (`src/semantic/lower.rs:870-871`), branching on `ctx.is_strict()` at **208 call sites** across `semantic/`. `src/semantic/env_grid.rs` (7,483 lines) maintains two separate grid compilers: `lower_grid_env` (lines `627..3380`, walking `EnvRow`/`EnvCell`) and `lower_strict_grid_env` / `lower_strict_named_env` (lines `3513..7483`, scanning flattened `TokenStream`s). `src/semantic/commands.rs` (19,745 lines) duplicates text-mode lowering (`lower_text_token` vs. `lower_strict_text_piece`) and environment expansion (`lower_streamed_begin_env`, `lower_strict_user_env_call`, `lower_session_expanded_user_env`, `lower_expanded_begin_env`).
* **Split Binding Environments**: `Session` uses `MacroEnv` + `MacroReadSet` (`engine: None`) without modular package support (`physics`, `\require`, `autoload`, `setoptions`, `tagformat`, `mathtools` options, equation numbering), whereas `RenderEngine` uses `EngineState` (`engine: Some`) and short-circuits `probe_macro` / `probe_env` / `probe_color` (`src/semantic/lower.rs:1051-1097`) **without** recording `MacroReadSet` probes.

### 1.2 Stacked State Machines, Syntax Leaks & Re-Lexing Round-Trips

* **Stacked Scope Automata & Manual Hook Boilerplate**: `cst.rs` runs an `OpenScope` delimiter/environment stack machine (`parse_tokens_to_elements`, lines `987..1123`), and `semantic/lower.rs` runs a *second* group/alignment stack machine (`ExpandedGroupFrame` on `group_stack`, `StrictState::align_stack`, `TagScope::tag_stack`, `EnclosingBoundary` at lines `61-209, 1980-2152`). Meanwhile, command handlers in `lower.rs` and `commands.rs` must manually invoke `attach_trailing_scripts` at **24 call sites**, and `PendingInfix` (`\over`) is wired directly into `ExpandedGroupFrame`.
* **Syntax Knowledge Leaked into Lexer & CST**: `lex_tokens` hardcodes `if word == "\\verb"` (`src/cst.rs:655`), and `cst.rs` hardcodes `env_accepts_opt_bracket`, `env_accepts_mand_brace`, `multlined` two-bracket, and `indentalign` three-bracket tables (`src/cst.rs:902-950, 1281-1341`), duplicating grammar definitions from `env_grid.rs`.
* **String Reconstruction & Re-Parsing Round-Trips (`43` `reconstruct_text` Sites)**:
  * `lower_user_env` (`src/semantic/env_grid.rs:268-449`) calls `CstNode::reconstruct_text()` into a heap `String`, runs `lex_tokens(&body_src)`, substitutes parameters, re-serializes into `combined_src`, calls `parse_cst(&combined_src)`, lowers the synthetic CST, and post-patches spans via `SynSpanMap`.
  * `array` column templates `>{...}`, `<{...}`, `@{...}` (`src/semantic/env_grid.rs:2329-2338`), `physics` expansions (`src/semantic/extra_pkgs.rs:2270-2310`), `lower_text_fragment` (`src/semantic/packages.rs:177-216`), and `mhchem` (`src/mhchem/mod.rs:232-282`) serialize expanded TeX strings and invoke `lex_tokens` / `parse_cst`, losing fine-grained argument provenance inside `\ce{...}` and templates.

### 1.3 Local-Edit Performance Cliffs (Prefix, Middle, Suffix & Unbalanced Live Typing)

1. **Unclosed-Delimiter Full-Relex Cliff on Suffix & Middle Typing (`src/cst.rs:2182-2228`)**:
   `reparse_sequence_with_reuse` aborts prefix/suffix reuse whenever `token_slice_balance(&mid_tokens).is_neutral()` is `false` or any sibling is `MalformedScope`, falling through to line `2228` (`let tokens = lex_tokens(next_interior)`). Typing `\frac{a` character-by-character at the end of a 1,000-term formula **re-lexes and re-parses the entire formula from byte `0` on every keystroke**.
2. **Flat `Arc<[CstElement]>` $O(N)$ Copies & $O(|T|)$ Subtree Recounting (`src/cst.rs:2091-2220`)**:
   `Root` and long sequences use flat arrays. Every top-level edit allocates `prefix_safe: Vec<bool>` of length $N + 1$, clones all $N$ elements, re-hashes all $N$ children, and runs `count_subtree_nodes(n)` ($O(|T|)$ full subtree traversal) on reused siblings. Stage 2 disables root memoization (`!is_root` at `src/semantic/lower.rs:524`), re-lowering all top-level items linearly on unbraced sums (`a_1 + ... + a_1000`).
3. **Whole-Environment Re-Lexing on `&` / `\\` Edits (`src/cst.rs:1967-2024`)**:
   Editing `&` or `\\` in row $r$ of an $M$-row `align` re-lexes and rebuilds **all** $M$ rows.
4. **Per-Keystroke Full Buffer & Tape Allocations (`src/session.rs:250-283`)**:
   `Session::edit` allocates a fresh full-document `next_src: String` and clones the entire `Vec<FlatCmd>` (`prev_cmds`) on every keystroke, while `MacroReadSet` probes `BTreeMap<(ProbeSpace, String), Option<u128>>` with heap-allocated `String` keys.

### 1.4 Ownership Blurring & Destructive Lowering Blocking Full-Featured LSP

* Grammar code directly mutates `TokenStream::rev_queue`, `LowerCtx`, `MacroEnv`, `EngineState`, `StrictState`, and `LowerBudget`.
* `CstNode` lacks nodes for commands, argument slots, scripts, infix fractions, `\left..\right`, or declarations; `SemanticNode` erases comments, control-word spellings (`\alpha` → `'α'`), `\newcommand`/`\def`/`\let`/`\definecolor`/`\newcolumntype` declarations, formal-to-actual `#1..#9` bindings, and halts at `first_err` in strict mode.

---

## 2. Clean-Slate Architecture, Single-Path `FullBuilder` & Naming Conventions

### 2.1 Ten Architectural Invariants (`INV-1` .. `INV-10`)

| Invariant | Mandate | Structural & Compile-Time Enforcement |
|---|---|---|---|
| **`INV-1` Single Grammar, Single Path & Single Codegen (`FullBuilder`)** | Rendering (`render_latex*`, `render_document*`, `render_latex_segments`) and stateful editing/LSP (`Session`, `Document`) execute the **exact same** scheduler, single-compiled `Element` hooks (`1×` WASM codegen), and concrete `&mut FullBuilder` (`parse_full` / `edit_parsed_formula`). Neither `is_strict()` nor a separate oneshot `BatchSink` / `parse_batch` path exists; sandboxed sub-fragment probes (`tagformat` delimiters, `\ref` dependency probes) execute directly on the live `Host` via `Host::eval_sandboxed_fragment`. | Single `Host<'a, 's>` driver; `tests/architecture_audit.rs` bans `BatchSink` / `parse_batch` / sub-parsers in `elements/`. |
| **`INV-2` Exact Pre-Error Strict Projection** | **Before the first `NoticeSource::Strict` (`seq == 0`) is emitted, `Host` executes pure TeX/MathJax control-flow with zero recovery mutations.** Recovery mutations (auto-closing unclosed groups, cell resynchronization) run **only after** `seq == 0` is recorded and `env_at_first_error` is frozen (or emit pure side-effect-free `NoticeSource::Recover` diagnostics). | Structural guarantee that `ParsedFormula::first_strict_error()` and `env_at_first_error` are exact strict projections of `ParsedFormula`. |
| **`INV-3` Syntax-Agnostic Kernel & Build-Time Tables** | `parse::core` knows **zero** specific TeX command names, environment headers, or package enums. Syntax nodes store `(ElementId(u16), RoleTag(u8))` resolved against a compile-time `&'static ElementRegistry` with build-time perfect-hash lookup and a per-instance `PkgMask(u64)` bitset (zero `OnceLock`/`LazyLock` globals). | `parse::core` imports nothing from `parse::elements`; build-time generated `element_index_data.rs`. |
| **`INV-4` Core as Sole Owner, Scheduler & `stack::Calls` Driver** | Only `parse::core` owns `TextRope`, `AtomScanner`, `CoreCursor`, `SpliceStack`, `GroupFrame` stacks, `SyntaxChunk` B-trees, `ParseCache`, `BindingEnv`, and `BudgetLedger`. Element hooks access Core strictly via concrete `&mut Host<'a, 's>` (`pub(in crate::parse::core)` fields — 100% static inlining, zero `dyn` vtable cost) and recurse via `src/stack.rs` (`Calls` / `Arena`). | Private fields on `Host`; `MAX_NESTING = 800` counts logical TeX nesting levels; iterative $O(1)$-stack `Drop` & worklist walks everywhere. |
| **`INV-5` Self-Contained Stateless Elements Covering Full TeX Algebra** | Every construct is a `const ElementSpec` declaring one of TeX's four exact roles — `Atom`, `NucleusModifier` (`^`, `_`, `'`, `\limits`), `ScopeSwitch` (`\color`, `\bf`, `\displaystyle` — recorded as list-segment style markers), or `GroupSplit` (`\over`, `\choose` — resetting denominator style to `group.entry_style`) — plus Core-owned container state (`host.group_state_mut::<T>()`). Elements own **zero** mutable state, buffers, lexers, or side stacks. | `#![forbid(unsafe_code)]` and zero static state in `parse::elements`. |
| **`INV-6` Zero Re-Lexing Round-Trips & Provenance `SpliceFrame`s** | Macros, `\newenvironment`, `array` `>{...}`/`<{...}` templates, `\DeclarePairedDelimiter`, `physics`, and `mhchem` (`mhchemParser` + `texify` + `MhchemReplacements` augmented with `ProvenanceBuf`) push pre-tokenized `SpliceFrame`s onto `CoreCursor` preserving user byte spans. | `AtomScanner` private to `parse::core::lexer`; zero mid-lowering `reconstruct_text() + parse_cst()` calls. |
| **`INV-7` Persistent 4-Metric `TextRope` & Position-Independent Green B-Trees** | Source text lives in an `Arc`-shared $B = 32$ `TextRope` (`<= 1024`-byte leaves summarizing `(byte_len, utf16_len, scalar_len, line_breaks)`), giving $O(1)$ snapshot cloning, sublinear prefix/middle/suffix edits without full-buffer `memmove`, and $O(\log N)$ UTF-8 / UTF-16 / UTF-32 conversion. Green nodes/chunks store only parent-relative `u32` lengths. | Zero absolute byte offsets in green trees ($O(1)$ prefix-shift immunity). |
| **`INV-8` Call-Span, Macro-Aware & Raw-Span-Safe $O(\log N + |\Delta|)$ Incremental Parse** | Call nodes enclose their full consumed argument/delimiter span (`\def\x#1\stop`, `\f[9]`) as non-isolating nodes; dirty windows respect `NodeFlags::OPAQUE_LEX` (`\verb`, `%`, `\ce`, plain `\text`), `DELIMITED_ARGS`, `PEEKED_AHEAD`, brace-depth-0 grid row breaks, and classify Dyck/barrier/split behavior against **`BindingEnv` + `ELEMENT_INDEX`**. | Verified by 50,000-step delimited-`\def` / `\let` / `autoload` / unbalanced differential fuzzing. |
| **`INV-9` Collision-Verified Cache, Exact `EnvEpoch`, Zero New Runtime Deps** | Cache hits on `hash128` buckets are always verified via `Arc::ptr_eq` or iterative structural `PartialEq`, keyed on chunk **entry** `ScopeStyle`. `BindingEnv` uses exact monotonic `(session_id, epoch: u64)` + CoW `Arc::ptr_eq` verification in `&mut ParseCache` (zero hash-collision aliasing, zero interior mutability on `Send + Sync` snapshots). `formula-core` adds **zero** new runtime dependencies. | `Cargo.toml` audit (`ttf-parser` + optional `serde` only). |
| **`INV-10` Unified Single-Word Public API (Zero `g/j/y` Identifiers)** | Consolidates onto existing `Session` (single formula), `Document` (multi-formula), and `Snapshot` (layout + optional syntax view), exposing concise single-word methods across Rust, C, Swift, Kotlin, C#, and TypeScript/WASM with zero `g`, `j`, or `y` letters in audited public identifiers. | Enforced by `zero_g_j_y_public_identifier_audit` in `tests/incremental.rs`. |

### 2.2 Ownership & Dataflow Topology

```mermaid
flowchart TB
    subgraph Kernel["1. Syntax-Agnostic Kernel (src/parse/core/) — CLOSED TO SYNTAX CHANGES"]
        ROPE["TextRope (B=32, <=1 KiB leaves: byte_len + utf16_len + scalar_len + line_breaks)"]
        CUR["AtomScanner + CoreCursor + Provenance SpliceStack"]
        HOST["Concrete Host&lt;'a, 's&gt; on stack::Calls Arena (Single FullBuilder + Transactional Sandbox)"]
        GRP["Core-Owned GroupFrame / RowFrame Stack (EntryStyle + StyleSegments + GroupSplit + State Slots)"]
        BTREE["SyntaxChunk B-Tree (B=32, Call-Span, Opaque-Lex & BindingEnv-Aware Dyck Horizon)"]
        ENV["CoW BindingEnv (PkgMask u64 + EnvEpoch u64 + CompactReadSet)"]
        ROPE --> CUR --> HOST
        HOST <--> GRP
        HOST <--> BTREE
        HOST <--> ENV
    end

    subgraph Elements["2. Self-Contained Stateless Elements (src/parse/elements/) — ADD SYNTAX HERE ONLY"]
        IDX["Build-Time ELEMENT_INDEX (Perfect Hash + FastDispatch Leaf Table)"]
        SPEC["const ElementSpec { role, algebra, slots, doc, dispatch, lsp }"]
        IDX --> SPEC
    end

    HOST -- "Static inline FastDispatch or single async/sync hook(&mut Host)" --> SPEC
    SPEC -- "Calls Host methods; zero owned state, side stacks, or sub-parsers" --> HOST

    HOST -- "Single FullBuilder (lossless green B-tree + bindings + strict projection)" --> FULL["ParsedFormula\n(parse_full & edit_parsed_formula)"]

    FULL --> COMP["Stage 3: compose / equations / linebreak -> Snapshot -> RenderTape (FCTP / FCGO)"]
    FULL --> LSP["Generic LSP Query Layer (src/lsp/) & Server (crates/formula-lsp/)"]
```

### 2.3 Single-Path `FullBuilder` & Transactional `Host` Sandboxing (Zero Dual-Path Drift)

Maintaining even a lightweight oneshot `BatchSink` / `parse_batch` path alongside `FullBuilder` introduces a second driver entry point, risks `CompactReadSet` / diagnostic drift whenever an element sub-evaluates a synthetic fragment (such as `tagformat` delimiters or `\ref` macro dependency probes), and encourages `is_full_sink()` branches inside element handlers. Instead, `Host<'a, 's>` holds a single concrete `&'s mut FullBuilder`:

```rust
// crates/formula-core/src/parse/core/sink.rs

pub(crate) struct FullBuilder {
    // Lossless SyntaxChunk B-tree frames, NodeSemanticIndex, SymbolTable,
    // multi-error Notices, and frozen env_at_first_error.
    sandbox_depth: u32,
    sandbox_first_error: Option<(ErrorId, String, u32)>,
    /* ... */
}

impl<'a, 's> Host<'a, 's> {
    #[inline]
    pub(crate) fn open_node(&mut self, elem: ElementId, role: RoleTag, mode: LexMode) -> NodeMarker {
        self.builder.open_node(elem, role, mode, false)
    }

    #[inline]
    pub(crate) fn close_node(&mut self, m: NodeMarker, sem: Option<&Arc<SemanticNode>>) {
        let _ = self.builder.close_node(m, sem, &[], false);
    }

    /// Evaluates a virtual TeX fragment (`tagformat` delimiter or `\ref` probe) directly on this
    /// single live `Host`: suppresses CST / LSP / outer `Notice` writes via `builder.enter_sandbox()`,
    /// rolls back `BindingEnv` on exit, and merges all probed dependencies directly into `active_read_set`.
    pub(crate) async fn eval_sandboxed_fragment<F, G>(/* ... */)
        -> (Vec<SemanticItem>, CompactReadSet, Option<(ErrorId, String, u32)>) { /* ... */ }
}
```

* **Zero Dual-Path Drift & `1×` Code Size**: Every element hook is compiled **once** and executes through **one** driver (`parse_full` / `edit_parsed_formula`), with **zero** `BatchSink` / `parse_batch` / `is_full_sink` branches anywhere in `src/parse/**` and **zero** top-level sub-parser calls inside `src/parse/elements/**`.

### 2.4 Public Naming & Zero-Deps Policy (`Session`, `Document`, `Snapshot`)

1. **Unified Public Handles & Zero-`g/j/y` Naming (`INV-10`)**:
   Public APIs unify onto **`Session`** (single formula), **`Document`** (multi-formula, matching `Renderer::document`), and **`Snapshot`** (layout + optional `ParsedFormula` syntax view):

   | LSP 3.17 Capability | `Session` / `Document` Method (Rust, Swift, Kotlin, C#, TS) | Public Return Type (Zero `g/j/y`) |
   |---|---|---|
   | Incremental Edit / Reset | `edit`, `reset`, `source` | `&Snapshot` / `&str` |
   | Diagnostics (Push & Pull) | `issues`, `notices`, `revision` | `&[ParseIssue]`, `&[Notice]`, `u64` |
   | Completion | `complete` | `Vec<Candidate>` |
   | Signature Help | `help` | `Option<CallHelp>` (`Vec<ParamInfo>`) |
   | Hover (+ Expansion & SVG) | `hover` | `Option<HoverInfo>` |
   | Go to Definition / Decl | `definition` | `Option<SourceLoc>` |
   | Find References | `references` | `Vec<SourceLoc>` |
   | Prepare & Scoped Rename | `rename` | `Result<Vec<TextEdit>, &'static str>` |
   | Semantic Tokens (Full/Delta) | `tokens`, `tokens_delta` | `Vec<TokenSpan>`, `TokenDelta` |
   | Document / Workspace Symbols | `outline` | `Vec<OutlineItem>` |
   | Code Actions & Quick-Fixes | `actions` | `Vec<EditAction>` (`Vec<Fix>`) |
   | Lossless Grid Formatting | `format` | `Vec<TextEdit>` |
   | Folding & Selection Ranges | `folds`, `expand` | `Vec<FoldSpan>`, `Vec<TextSpan>` |
   | Highlights & Linked Editing | `occurrences`, `paired` | `Vec<TextSpan>`, `Option<LinkedSpans>` |
   | Color Picker & Inlay Hints | `swatches`, `hints` | `Vec<ColorSwatch>`, `Vec<InlineHint>` |

   Position unit negotiation uses `pub enum CodeUnit { Utf8 = 0, Utf16 = 1, Utf32 = 2 }`.

2. **Runtime Dependency Policy (`INV-9`)**:
   * **`crates/formula-core`**: **Zero new runtime dependencies** (`ttf-parser` + optional `serde` only). Small inline buffers use a safe 50-line in-crate `InlineSlice<T, const N: usize>` modeled on `CompactText` (`src/cst.rs:135-183`), and optional slices use `Option<Arc<[T]>>`.
   * **`crates/formula-lsp`**: Uses existing workspace `serde` + `serde_json` (`Cargo.toml:19-20`) over synchronous `std::io::{BufRead, Write}` `Content-Length` JSON-RPC 2.0 framing — zero async runtime (`tokio`) or `tower-lsp` required (see [§8 Open Review Decisions](#8-open-review-decisions)).

### 2.5 Repository File Layout

```text
crates/
├── formula-core/src/
│   ├── parse/                          # Replaces src/cst.rs and src/semantic/ (atomic cutover in Phase 3)
│   │   ├── mod.rs                      # Unified entry points: parse_full & edit_parsed_formula
│   │   ├── element.rs                  # ElementId, ElementRole, ElementSpec, SlotSpec, ElementDispatch, ElementLspHooks
│   │   ├── host.rs                     # Concrete Host<'a, 's> & GroupFrame / RowFrame state API
│   │   ├── tree.rs                     # ParsedFormula, SyntaxNode, SyntaxChunk, RedCursor (iterative Drop/Eq)
│   │   ├── symbol.rs                   # NamespaceId, SymbolId, MacroShapeSummary, DefRecord, RefRecord
│   │   ├── notice.rs                   # ErrorId, NoticeSource (Strict vs Recover), NoticeLevel, Notice, Fix
│   │   ├── core/                       # SYNTAX-AGNOSTIC KERNEL (pub(in crate::parse::core))
│   │   │   ├── rope.rs                 # Persistent B=32 TextRope (byte + utf16 + scalar + line summaries)
│   │   │   ├── lexer.rs                # Lossless AtomScanner parameterized by LexMode
│   │   │   ├── cursor.rs               # CoreCursor + Provenance SpliceFrame virtual stream
│   │   │   ├── dyck.rs                 # BindingEnv-aware, Call-Span & Opaque-Lex-safe incremental Dyck algebra
│   │   │   ├── incremental.rs          # B=32 SyntaxChunk split/join, prefix/mid/suffix/grid reparser
│   │   │   ├── env.rs                  # CoW BindingEnv, PkgMask(u64), EnvEpoch(u64), CompactReadSet
│   │   │   ├── cache.rs                # Collision-verified ParseCache keyed on chunk entry ScopeStyle
│   │   │   ├── sink.rs                 # Single FullBuilder + transactional sandbox guards
│   │   │   └── driver.rs               # Core loop on src/stack.rs Calls + GroupFrame style-segment lifecycle
│   │   └── elements/                   # SELF-CONTAINED STATELESS SYNTAX ELEMENTS
│   │       ├── mod.rs                  # Static PackageCatalog & build-time element_index_data.rs
│   │       ├── groups.rs               # `{...}`, `\begingroup..\endgroup`, `\left..\middle..\right`
│   │       ├── modifiers.rs            # NucleusModifiers: `^`, `_`, `'`, `\limits`, `\nolimits`
│   │       ├── fractions.rs            # Prefix `\frac`/`\genfrac` + GroupSplit `\over`/`\choose`/`\above`
│   │       ├── radicals_accents.rs     # `\sqrt`, `\root..\of`, accents, `\overline`, `\overbrace`, arrows
│   │       ├── symbols_switches.rs     # FastDispatch symbols/operators + ScopeSwitch `\color`, `\bf`, sizes
│   │       ├── boxes.rs                # `\boxed`, `\colorbox`, `\bbox`, `\cancel`, `\enclose`
│   │       ├── text.rs                 # `\text`, `\mbox`, `\parbox`, `textmacros`, opaque `\verb`
│   │       ├── defs.rs                 # `\def`, `\newcommand`, `\let`, `\DeclareMathOperator`, `\definecolor`
│   │       ├── refs_tags.rs            # `\label`, `\ref`, `\eqref`, `\tag`, `\notag`, `\newtagform`
│   │       ├── grids.rs                # Unified `amsmath`, `array`, `colortbl`, `cases`, `empheq`
│   │       ├── mathtools.rs            # `\DeclarePairedDelimiter*`, colons, laps, `\Aboxed`, `\mathtoolsset`
│   │       ├── physics.rs              # Pre-tokenized `xparse` specs (`\qty`, `\dv`, `\pdv`, `\vb`, `\mqty`)
│   │       ├── mhchem.rs               # `\ce`, `\cf`, `\pu`, `\bond` -> ProvenanceBuf -> SpliceFrame
│   │       ├── bussproofs.rs           # `prooftree`, `\Axiom*`, `\*Inf*` (GroupState), no-op `\fCenter`
│   │       ├── amscd.rs                # `CD` environment & `@>>>` / `@VVV` arrow elements
│   │       └── pkg_control.rs          # `\require`, `\setOptions`, `noerrors`, `noundefined`, `html`, `action`
│   ├── document.rs                     # Stateful multi-formula `Document` incremental DAG
│   ├── lsp/                            # Zero-I/O editor/LSP query implementations on Session & Document
│   └── ...
└── formula-lsp/                        # Thin stdio Content-Length JSON-RPC 2.0 server binary
```

---

## 3. The `Element` Hook Contract — Adding Syntax in One File with Zero Core Edits

### 3.1 Four Exact TeX Algebraic Roles & Single-Codegen `ElementDispatch`

TeX math lists (`tex.web` §§1181–1186, *The TeXbook* Ch. 17) have four distinct structural roles modeled directly by `ElementRole`:

```rust
// crates/formula-core/src/parse/element.rs

#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ElementId(pub u16);

#[repr(transparent)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RoleTag(pub u8);

pub enum ElementRole {
    /// Produces a math/text list item (`\frac`, `\sqrt`, `{...}`, `\left..\right`, `\begin{...}`, `\ce`).
    Atom,
    /// Modifies the preceding math-list atom (`prev: Option<AtomEntry>`, looking past non-atom
    /// `StyleSwitch` markers so `x\rm^2` / `x'\rm^2` attach to `x` / `x'`), or synthesizes an empty
    /// nucleus if none exists in the current segment: `^`, `_`, `'`, `\limits`, `\nolimits`, `\displaylimits`.
    NucleusModifier,
    /// Mutates active style state in Two-Tier TeX / e-TeX scoping (`tex.web`, `etex.ch` `[48.1191]`):
    /// (a) math-list `style_node`s (`\displaystyle`..`\scriptscriptstyle`) append `ListEntry::StyleSwitch`
    /// to the active `mlist` (reset at `GroupSplit` `\over`, preserved across `\middle` on the spliced `mlist` `q`);
    /// (b) group-local declarations (`\color`, `\large`/size, `\rm`/`\bf` `\fam`, `\hsize`) bind to the active
    /// TeX group — persisting across `GroupSplit` `\over` until `}`, while popping at `\middle`'s `unsave` + `push_math`!
    ScopeSwitch,
    /// Partitions the enclosing `GroupFrame` `mlist` at the split point (`tex.web` `math_fraction`; at most
    /// one per group, else `AmbiguousUseOf`), keeping `mlist` `style_node`s (`\displaystyle`) inside the
    /// numerator while group-scoped `\color` / size / `\fam` declarations continue into the denominator:
    /// `\over`, `\atop`, `\choose`, `\brack`, `\brace`, `\above`, `\*withdelims`.
    GroupSplit,
}

/// Hot-path inline table dispatch + single-compiled (`1x` WASM size) sync/async element callbacks.
#[derive(Copy, Clone)]
pub enum ElementDispatch {
    FastSymbol { ch: char, class: SemAtomClass, sym_kind: SymKind },
    FastLargeOp { large: char, small: char, limits: SemLimits },
    FastSpace { dim: SemDim },
    FastStyleSwitch(StyleMutation),
    /// Synchronous leaf callback (compiled ONCE; zero `stack::Calls` frame needed).
    Sync(fn(&mut Host<'_, '_>, TriggerSite) -> Option<SemanticItem>),
    /// Straight-line `async` callback compiled ONCE and executed on `src/stack.rs` `Calls` arena!
    Stacked(for<'p, 'a, 's> fn(&'p mut Host<'a, 's>, TriggerSite) -> crate::stack::Frame<'p>),
}

pub struct ElementSpec {
    pub id: ElementId,
    pub debug_name: &'static str,
    pub package: PkgId,
    pub triggers: &'static [TriggerPattern],
    pub active_modes: ModeMask,
    pub role: ElementRole,
    pub algebra: ElementAlgebra,
    pub slots: &'static [SlotSpec],     // Drives recovery, completion, snippets & call help
    pub doc: ElementDoc,
    pub dispatch: ElementDispatch,
    pub finalize_split: Option<SplitFinalizer>, // Present iff `role == ElementRole::GroupSplit`
    pub lsp: ElementLspHooks,
}

#[derive(Copy, Clone, Debug)]
pub struct ElementAlgebra {
    pub dyck: DyckContribution,         // Neutral | Open(GroupTag) | Close(GroupTag)
    pub barrier: BarrierMask,           // CELL_AMP | ROW_BRK (active at relative brace depth 0!) | MIDDLE | OF
    pub body: BodyStructure,            // Inline | Sequence | Grid { cell_sep, row_sep }
    pub mutates_env: bool,              // `\def`, `\newcommand`, `\let`, `\definecolor`, `\require`, `\setOptions`
    pub mutates_container_state: bool,  // `bussproofs` `\AxiomC`..`\DisplayProof`, `\cellcolor`, `\tag` (`HAS_CONTAINER_STATE`)
    pub opaque_lex: bool,               // `\verb` and raw-scanned payloads (`NodeFlags::OPAQUE_LEX`)
}
```

### 3.2 Concrete `Host<'a, 's>` & Core-Owned Style Segments / Container State

`Host<'a, 's>` is a concrete struct with `pub(in crate::parse::core)` fields (100% static dispatch, zero `dyn` indirect calls):

```rust
// crates/formula-core/src/parse/host.rs

pub struct Host<'a, 's> {
    pub(in crate::parse::core) calls: crate::stack::Calls,
    pub(in crate::parse::core) rope: &'a TextRope,
    pub(in crate::parse::core) cursor: CoreCursor<'a>,
    pub(in crate::parse::core) env: &'s mut BindingEnv,
    pub(in crate::parse::core) groups: Vec<GroupFrame>,
    pub(in crate::parse::core) logical_depth: u16, // Counts TeX groups/args ONLY (MAX_NESTING = 800)
    pub(in crate::parse::core) budget: BudgetLedger,
    pub(in crate::parse::core) strict_errored: bool, // Gates INV-2: no recovery mutation while false!
    pub(in crate::parse::core) builder: &'s mut FullBuilder,
}

impl<'a, 's> Host<'a, 's> {
    // ── 1. Atomic Cursor & Opaque Raw-Span Scanning ──
    #[inline] pub fn lex_mode(&self) -> LexMode { /* ... */ }
    #[inline] pub fn peek_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> { /* ... */ }
    #[inline] pub fn eat_atom(&mut self, role: RoleTag, class: SemTokClass) -> RelSpan { /* ... */ }
    pub fn scan_opaque_until(&mut self, rule: OpaqueScanRule, role: RoleTag) -> Result<RelSpan, Notice> { /* ... */ }

    // ── 2. Heap-Safe Nested Parsing via `src/stack.rs` (Increments `logical_depth` by TeX rules) ──
    pub async fn parse_math_field(&mut self, slot: &SlotSpec, caller_cs: &str) -> SemanticItem { /* ... */ }
    pub async fn parse_opt_bracket(&mut self, slot: &SlotSpec) -> Option<BracketSlice> { /* ... */ }
    pub async fn parse_group_until(&mut self, stop: StopCond, mode: LexMode) -> (Vec<SemanticItem>, StopOutcome) { /* ... */ }

    // ── 3. List-Segment Style Switches, Whole-Group Splits & Container State Slots ──
    /// Applies a math-list `style_node` (`\displaystyle`..`\scriptscriptstyle`) or group-local declaration
    /// (`\color{red}`, `\bf`, `\large`, `\hsize`) to the active `mlist` / `GroupFrame`.
    pub fn push_style_switch(&mut self, switch: StyleMutation, span: RelSpan);

    /// Closes the current `mlist` into the numerator, records the `GroupSplit` (`\over`, `\choose`, `\above`),
    /// and opens a fresh denominator `mlist` (resetting `mlist` `MathLevel` while keeping `GroupFrame`
    /// `\color`/size/`\fam`). Emits `DiagOrigin::Strict` `ErrorId::AmbiguousUseOf` on a second split.
    pub fn record_group_split(&mut self, spec: GroupSplitRecord) -> Result<(), Notice>;

    /// Accesses Core-owned per-group or per-row accumulator state keyed by `T: GroupExtState`
    /// (`bussproofs` proof stack, `align` `RowTagSpec`, `colortbl` `\rowcolor`/`\cellcolor`, `\shoveleft`),
    /// automatically flagging the active `SyntaxChunk` with `NodeFlags::HAS_CONTAINER_STATE` (cleared once
    /// the owning `GroupFrame` / `RowFrame` closes).
    pub fn group_state_mut<T: GroupExtState>(&mut self) -> &mut T;
    pub fn row_state_mut<T: RowExtState>(&mut self) -> Option<&mut T>;

    // ── 4. 4-Tier Scoped Symbol Resolution, `SpliceFrame` Expansion & Multi-Error Notices ──
    pub fn resolve_symbol(&mut self, ns: NamespaceId, sym: SymbolId, span: RelSpan) -> SymbolLookup;
    pub fn define_symbol(&mut self, decl: BindingDecl) -> DefId;
    pub fn push_splice(&mut self, frame: SpliceFrame) -> Result<(), Notice>;
    pub fn emit_strict_error(&mut self, id: ErrorId, msg: impl Into<String>, span: RelSpan, strict_off: u32);
    pub fn emit_recovery_notice(&mut self, id: ErrorId, level: NoticeLevel, msg: impl Into<String>, span: RelSpan, fixes: &[Fix]);
}
```

### 3.3 4-Tier Trigger Priority & Conflict Resolution Rules

`Host::resolve_control_seq` enforces MathJax 4.1.3's exact priority semantics (`pkg_catalog.rs:30-119`):

1. **Frozen `@builtin@` Token**: Captured at `\let\alias=\prim` definition time; resolves directly to the captured `ElementSpec` regardless of later `\def\prim` overrides.
2. **User `BindingEnv` (`NamespaceId::CONTROL_SEQ` / `ENVIRONMENT`)**: Group-local and global `\def`, `\gdef`, `\edef`, `\xdef`, `\newcommand`, `\renewcommand`, `\let`, `\DeclareMathOperator`, and `\DeclarePairedDelimiter` bindings shadow all package built-ins (`\let\x=\undefined` tombstones stop lookup immediately and emit `UndefinedControlSequence`). Every lookup records a positive or negative probe in `CompactReadSet`.
3. **Active Package Priority (`PrioritizedPkgOrder` + `PkgMask(u64)`)**:
   * Host-configured extra packages (`RenderOptions::packages`) receive `ADDED_PRIORITY = -1`, overriding default packages (`DEFAULT_PRIORITY = 5`) — e.g., host-loaded `physics`'s `\bra` overrides default `braket`'s `\bra`.
   * Packages loaded dynamically in-formula via `\require{pkg}` or `autoload` append **after** already-active packages without usurping commands an earlier active package already owns.
4. **`autoload` Read-Triggers-Write Fallback**: If `autoload` is active and an unbound trigger maps to an unloaded package `P` (not emptied via `autoload: { P: [] }`), `Host` activates `P` (updating `env.active_pkgs`, bumping `env.epoch`, and recording the probe in `CompactReadSet`) and dispatches to `P`'s `ElementSpec`.

### 3.4 Seven Complete `Element` Archetype Walkthroughs

#### 1. Prefix Command on `stack::Calls` (`\frac`, `\genfrac`) — `1×` Compiled Straight-Line `async`
```rust
// crates/formula-core/src/parse/elements/fractions.rs

fn frac_frame<'p, 'a, 's>(
    host: &'p mut Host<'a, 's>,
    site: TriggerSite,
) -> crate::stack::Frame<'p> {
    let calls = host.calls();
    calls.frame(|| async move {
        let m = host.open_node(ELEM_FRAC.id, ROLE_ROOT, LexMode::Math);
        let cmd_span = host.eat_atom(ROLE_CMD, SemTokClass::BuiltinCommand);
        let cs = site.cs_display();
        let num = host.parse_math_field(&ELEM_FRAC.slots[0], cs).await;
        let den = host.parse_math_field(&ELEM_FRAC.slots[1], cs).await;
        let total_span = cmd_span.cover(num.span()).cover(den.span());
        let node = SemanticNode::arc(total_span.len, SemanticKind::Frac {
            num: num.rebased(total_span.start),
            den: den.rebased(total_span.start),
            line_thickness: None,
            open_delim: None,
            close_delim: None,
            style_override: FracStyle::from_trigger(site.trigger_idx),
            align_num: ColPlacement::Mid,
        });
        host.close_node(m, Some(&node));
        host.push_item(SemanticItem::at(total_span, node));
    })
}
```
Notice that in `Sink::Full`, `ELEM_FRAC`'s `SyntaxNode` spans `[cmd_span.start .. total_span.end]`, covering **all consumed argument tokens** as a single node!

#### 2. `ElementRole::NucleusModifier` (`^`, `_`, `'`, `\limits`, `\nolimits`, `\displaylimits`)
Inspects the preceding `AtomEntry` in the active segment (looking past non-atom `StyleSwitch` markers; `None` → empty `Placeholder` nucleus) and coalesces contiguous prime runs with an immediately following `^` (`x'^2` → `x^{\prime 2}`). An intervening `ScopeSwitch` (`\rm`) or `_` commits the open prime run to `sup` without pushing an atom, so `x'\rm^2` attaches `^2` to `x'` and emits `DiagOrigin::Strict` `DoubleExponent` (`"Double exponent: use braces to clarify"`, preserving `main`'s recorded TeXbook Appendix B departure in `docs/mathjax-architecture.md:192`, alongside `x^a^b` and `x''_1^2`). A prime arriving after an already-closed superscript (`x^2'`, `x'_1'`) emits `DoubleExponentPrime` (`"Prime causes double exponent: use braces to clarify"`, `commands.rs:1894`), duplicate `_` (`x_a_b`) emits `DoubleSubscripts`, and `\limits`/`\nolimits`/`\displaylimits` on a non-operator emits `MisplacedLimits` (`commands.rs:2021`).

#### 3. `ElementRole::ScopeSwitch` + `ElementRole::GroupSplit` vs. `\left..\middle..\right` Styling
```rust
// crates/formula-core/src/parse/elements/symbols_switches.rs

fn parse_color_switch(host: &mut Host<'_, '_>, _site: TriggerSite) -> Option<SemanticItem> {
    let m = host.open_node(ELEM_COLOR.id, ROLE_ROOT, host.lex_mode());
    let cmd_span = host.eat_atom(ROLE_CMD, SemTokClass::BuiltinCommand);
    if let Some((paint, arg_span)) = read_color_spec_into(host, ROLE_MODEL, ROLE_COLOR_VAL) {
        // Updates `GroupFrame::group_style` AND appends inline `StyleChange(Ink(paint))` to the active `mlist`!
        host.push_style_switch(StyleMutation::Ink(paint), cmd_span.cover(arg_span));
    }
    host.close_node(m, None);
    None
}
```
Following verbatim TeX (`tex.web` `math_fraction` / `fin_mlist`), e-TeX (`texk/web2c/etexdir/etex.ch` `[48.1191]` `l.2612-2621`), and LaTeX `color.sty`:
1. **`GroupSplit` (`\over`, `\choose`, `\*withdelims`) — `mlist` Split Within One Group** (live on `main` in `tests/render.rs:2329-2351, 2731-2740` and recorded in `docs/mathjax-architecture.md:276-277`):
   * `host.record_group_split(...)` closes the numerator `mlist` and opens a fresh denominator `mlist` without ending the TeX group: math-list `style_node`s (`\displaystyle`..`\scriptscriptstyle`) stay confined to the numerator (`{\displaystyle a \over b}` sets `a` in display style and `b` in denominator style), whereas group-local `\color`, `\large`/size, and `\rm`/`\bf` (`\fam`) persist across `\over` until `}` (`{\large a \over b}` == `{\large{a \over b}}`, `{a \large b \over c}` scales `b`, the rule, and `c`; `{\color{red} x \over y}` and `{a \color{red} x \over y}` color `x`, the rule, and `y` red while leaving `a` uncolored).
   * **Outer delimiters**: `fin_mlist` sizes both delimiters at end-of-group (`{\large a \choose b}`), whereas `\color{red}` pushes its color whatsit inside the numerator *after* group entry — so the **opening delimiter** (`(` in `{\color{red} a \choose b}` / `{\color{red} x \atopwithdelims() y}`) keeps **`group.entry_style` ink** (`None`), while the rule, denominator, and **closing delimiter** (`)`) take `red`.
2. **`\left .. \middle .. \right` — `unsave` + `push_math(math_left_group)` Spliced Onto One `mlist`** (`etex.ch` `[48.1191]`):
   * At each `\middle`, e-TeX runs `q := fin_mlist(p); unsave; {end of |math_left_group|}` and then `push_math(math_left_group); link(head) := q; tail := p; delim_ptr := p;`:
     * **Continuous `mlist` `style_node`s (`\displaystyle`..`\scriptscriptstyle`)**: remain on `q` and **persist across `\middle`** (`\left(\scriptstyle a \middle| b \right)` keeps `b` in `\scriptstyle`; added to `docs/mathjax-architecture.md` §Departures in Phase 2 alongside `ELEM_LEFT_RIGHT`).
     * **Group-local state (`\rm`/`\bf` `\fam`, `\large`/size, `\color`'s `\aftergroup\reset@color`, local `\def`/`\let`)**: **`unsave` restores all local state at `\middle`** back to `\left`'s enclosing entry state! Because `\middle`'s delimiter noad `p` is linked into `q` *before* `unsave`, **`\middle` (and `\right` at the end of the final segment) renders its delimiter with the style/ink/scale active immediately before the cut point**, while content *after* `\middle` restores the outer color, font, size, and bindings (`\left(\color{red} a \middle| b \right)` colors `a` and `|` red while `b` and `)` are uncolored; `\left(\rm a \middle| b \right)` restores `b` to italic; `\left(\large a \middle| b \right)` restores `b`'s size; `\left(\color{red} a \right)` colors `)` red — unifying `main`'s legacy `lower.rs:2719-2722` vs. `tests/incremental.rs:2216-2276` #57 & `tests/render.rs:2769` split in Phase 2).
3. `ELEM_OVER.lsp.on_actions` offers *"Convert `{num \over den}` to `\frac{num}{den}`"*.

#### 4. Brace-Depth-Exact Grid Environments (`\begin{array}{c} {a \\ b} \end{array}`)
`ELEM_ENV_ARRAY` declares `body: BodyStructure::Grid { cell_sep: BarrierMask::CELL_AMP, row_sep: BarrierMask::ROW_BRK }` and header slots `[OptBracket("pos"), MandPreamble("cols")]`. Inside a grid cell:
* **At relative brace depth `0` (`brace_depth_in_cell == 0`)**: `&` ends the cell, and `\\` (with optional `*` and `[dimen]`) or `\cr` ends the row (`ROW_BRK`).
* **Inside `{...}` (`brace_depth_in_cell > 0`)**: Matching MathJax 4.1.3, `\\` is **not** a grid row separator — it is a valid in-brace newline (`SemanticKind::LineBreak`), so `\begin{array}{c} {a \\ b} \end{array}` produces **1 row, 1 cell** containing `a`, newline, `b`! Conversely, `&` at `brace_depth_in_cell > 0` immediately emits `DiagOrigin::Strict` `ErrorId::Misplaced` (`"Misplaced &"`).

#### 5. Cross-Sibling Container State (`bussproofs` & Standalone `\fCenter`)
* `\AxiomC`, `\LeftLabel`, `\RightLabel`, `\dashedLine`, `\BinaryInfC`..`\QuinaryInfC`, and `\DisplayProof` (`algebra.mutates_container_state = true`) store their proof stack in Core's enclosing `GroupFrame` via `host.group_state_mut::<ProofGroupState>()`, drained into `SemanticKind::ProofTree` on `\DisplayProof` or `prooftree` exit. `NodeFlags::HAS_CONTAINER_STATE` excludes unbraced proof chunks from partial chunk-level `ParseCache` reuse while clearing at the closed `prooftree` / `{...}` boundary (§5.2–§5.3).
* `ELEM_FCENTER` is a standalone no-op `ElementRole::Atom` (`empty Row`, matching `BussproofsMethods.FCenter`), while `\Axiom$...\fCenter...$` and `\*Inf$...\fCenter...$` split their `$...$` token slice on the first top-level `\fCenter` token.

#### 6. Opaque Raw-Scan (`\verb`) & Provenance-Preserving `mhchem` (`\ce`, `\pu`)
* **`ELEM_VERB` (`algebra.opaque_lex = true`)**: Calls `host.scan_opaque_until(OpaqueScanRule::VerbDelimiter, ROLE_BODY)` — zero `\verb` special-casing in `AtomScanner`, and `NodeFlags::OPAQUE_LEX` prevents incremental dirty-window splitting inside `\verb|{|`.
* **`ELEM_CHEM_CE`**: Retains `mhchemParser` 4.2.1 (`mhchem/parser.rs`, `machines.rs`, `machines_data.rs`) + `texify.rs` + all 6 build-time `REPLACEMENTS` regexes (`mhchem/mod.rs:188-248`) so cross-boundary rewrites like `\ce{$\longrightleftharpoons$}` and `\ce{A ->[$\longrightarrow$] B}` work identically to MathJax, writing into a `ProvenanceBuf` that tokenizes once into a cached `SpliceFrame` on `CoreCursor`.

#### 7. In-Scope Extension Walkthrough (`mathtools` `\DeclarePairedDelimiter{\norm}{\lVert}{\rVert}`)
Adding an in-scope command defines one static `ElementSpec` in `elements/mathtools.rs` (`algebra.mutates_env = true`, 3 `SlotSpec`s, calling `host.define_symbol(NamespaceId::CONTROL_SEQ, ...)`) and adds `&ELEM_DECLARE_PAIRED_DELIM` to `PKG_MATHTOOLS.elements` — **zero edits in `parse::core`, `compose`, or `lsp`**.

---

## 4. `ParsedFormula`, Pre-Error Equivalence (`INV-2`) & Iterative `Drop`

In `Sink::Full` (`Session` and `Document`), `Snapshot` attaches `Arc<ParsedFormula>`:

```rust
// crates/formula-core/src/parse/tree.rs

#[derive(Clone, Debug)]
pub(crate) struct ParsedFormula {
    pub rope: TextRope,
    pub syntax_root: Arc<SyntaxNode>,
    pub program: LoweredProgram,
    pub sem_index: Arc<NodeSemanticIndex>,
    pub symbols: Arc<SymbolTable>,
    /// Frozen CoW snapshot captured when `strict_seq == 0` is emitted (`None` if error-free).
    /// Used by `render_document*` so post-error `\def`, `\gdef`, `\label`, `\require` NEVER leak!
    pub env_at_first_error: Option<BindingEnv>,
    /// Post-recovery environment used for best-effort live editor completion after a typo.
    pub env_after_recovered: BindingEnv,
    pub notices: Arc<[Notice]>,
    pub stats: StepStats,
}
```

### 4.1 Structural Proof of Strict Parity (`INV-2` & `NoticeSource`)

Because **zero recovery mutations are permitted while `host.strict_errored == false` (`INV-2`)**:
* On `\begin{array}{c} {a \\ \undefinedcs \end{array}`, `brace_depth_in_cell == 1` at `\\`, so `\\` parses as an in-brace `LineBreak` (not a row break!), continues to `\undefinedcs`, and emits `NoticeSource::Strict { seq: 0 }` `UndefinedControlSequence` — identical to MathJax 4.1.3!
* On `\begin{array}{c} {a \\ b \end{array}`, `\\` parses as an in-brace `LineBreak`, `\end{array}` encounters the unclosed `{`, and emits `DiagOrigin::Strict { seq: 0 }` `MissingBeginExtraEnd` at `\end{array}`'s `strict_offset` — **only after** `seq == 0` is recorded and `env_at_first_error` is frozen does recovery heal the unclosed `{` and attach a `DiagOrigin::Recovery` quick-fix notice on `{`!
* On `\def\foo{y} \undefinedcs \def\baz{x}`, `seq == 0` on `\undefinedcs` freezes `env_at_first_error` (preserving `\foo`, excluding `\baz`), freezes `strict_exported_labels`, and sets `strict_eq_increment = 0` for `render_document*`.

### 4.2 Iterative $O(1)$-Machine-Stack `Drop`, `PartialEq` & Worklist Traversals

`SyntaxNode` and `SyntaxChunk` implement iterative heap-worklist `Drop` and iterative `PartialEq` (verified at **200,000 nesting levels on a `2 MiB` thread stack** in `tests/stress.rs`), and all LSP queries (`format`, `tokens`, `outline`, `expand`, `RedCursor`) use explicit `Vec` worklists with zero machine-stack recursion.

---

## 5. Sublinear Incremental Engine, End-to-End Complexity & `Document` DAG

### 5.1 Persistent 4-Metric `TextRope` ($B = 32$) & Ping-Pong `RenderTape`

1. **Persistent `TextRope`**: Weight-balanced `Arc` B-tree ($B = 16..32$) over `<= 1024`-byte UTF-8 leaves, with each internal node storing a 16-byte summary `(byte_len: u32, utf16_len: u32, scalar_len: u32, line_breaks: u32)`:
   * Snapshot retention in `Snapshot` / undo history is **$O(1)$ (`Arc::clone`)** with zero full-buffer copy.
   * Prefix, middle, and suffix edits copy at most one `<= 1 KiB` leaf + $O(\log N)$ internal nodes (no `String::replace_range` tail `memmove`).
   * All three `CodeUnit::{Utf8, Utf16, Utf32}` `(line, character)` ↔ byte offset conversions run in **$O(\log N)$ directly on `TextRope` summaries** (using `scalar_len` to distinguish 4-byte supplementary scalars from pairs of 2-byte BMP scalars without scanning leaves!).
2. **Double-Buffered `RenderTape`**: `Session` swaps two reusable `RenderTape` buffers (`emit_tape_into`), eliminating per-keystroke `Vec<FlatCmd>` clones.

### 5.2 Call-Span, `BindingEnv`-Aware & `OPAQUE_LEX`-Safe Incremental Reparser

To handle TeX's context-dependent argument ranges — including **delimited `\def` parameters** (`\def\x#1\stop{[#1]} \x a b c \stop d`), **9-argument macros spanning multiple leaves** (`\newcommand\f[9]{...}`), and **optional lookahead commands** (`\newcommand\opt[1][d]`, `\sqrt`, `\DeclarePairedDelimiter`, `physics` `\sin(x)`):

* **Full Argument-Span Call Nodes (`!can_isolate_descent`)**: Every macro invocation and argument-reading `Element` produces a single `SyntaxNode` spanning from its trigger token through **all tokens and trailing trivia inspected up to its completion, lookahead, or recovery point** (`[\x .. \stop]`, `[\f .. {9}]`, or `[\f a   ]` when `#2` recovers at EOF), marked **non-isolating** (`!can_isolate_descent`). Any edit inside `a b c`, deleting `\stop`, or appending `b` after `[\f a   ]` lands inside or directly on the right boundary of that call node, ascending to its parent container so re-parsing always starts at or before `\x` / `\f`!
* **Delimited-Argument & Lookahead Seam Flags (`DELIMITED_ARGS`, `PEEKED_AHEAD`, `RECOVERED_AT_END`)**:
  * Calls to delimited `\def` templates set `NodeFlags::DELIMITED_ARGS` and record their delimiter token signature in the enclosing `SyntaxChunk` summary: if an edit inserts or exposes a matching delimiter token (or if an unclosed delimited call ran to the end of the scope), `split_chunk_btree` expands `dirty_range` leftward back to the delimited call start!
  * Calls that peeked past their last consumed token (`\opt x` checking for `[`, `\sqrt x` checking for `[`, `\norm x` checking for `*`/`[`, `\sin x` checking for `(`) set `NodeFlags::PEEKED_AHEAD`, and incomplete recovered calls (`\sqrt` at EOF) set `NodeFlags::RECOVERED_AT_END`; any edit touching their right boundary (across trivia) pulls that call into `dirty_range`.

```rust
// crates/formula-core/src/parse/core/incremental.rs

pub(crate) fn reparse_incremental(
    prev_root: &Arc<SyntaxNode>,
    next_rope: &TextRope,
    del: Range<u32>,
    ins_len: u32,
    env_in: &BindingEnv,
    cache: &mut ParseCache,
) -> ParsedFormula {
    // 1. O(log N) descent stopping ONLY at true isolating containers (`BraceGroup`, `CmdGroup`,
    //    `EnvBlock`, `EnvRow`, `EnvCell`, `Root`) — NEVER stopping inside `OPAQUE_LEX` or a
    //    macro/command call node (`\x a b c \stop`, `\f{1}..{9}`).
    let zipper = descend_to_isolating_container(prev_root, next_rope, del.clone(), ins_len);

    // 2. O(log N) B-tree split around `del`:
    //    - Expands to cover any intersected/adjacent `OPAQUE_LEX` node (`\verb|...|`, `%..\n`, `\ce{..}`).
    //    - Expands leftward across any `RECOVERED_AT_END`, `PEEKED_AHEAD`, token-coalescing seam,
    //      or active `DELIMITED_ARGS` call whose delimiter appears in the edited slice; expands
    //      rightward across any adjacent `NucleusModifier` (`^`, `_`, `'`, `\limits`).
    let win = split_chunk_btree(&zipper.container, next_rope, del, ins_len, env_in);

    // 3. Scan ONLY `next_rope.slice(win.next_bytes)` under `zipper.entry_lex_mode` -> O(|Δ|)!
    let dirty_atoms = AtomScanner::scan_rope_slice(next_rope, win.next_bytes.clone(), zipper.entry_lex_mode);

    // 4. Classify `dirty_atoms` against BOTH `env_in` (user macros, `\let`, `MacroShapeSummary`,
    //    delimited `\def` patterns, `autoload` triggers) AND `&'static ELEMENT_INDEX`, tracking
    //    brace depth so `\\` inside `{...}` is NOT misclassified as a `ROW_BRK`!
    let algebra = evaluate_dirty_algebra(&dirty_atoms, env_in);

    match plan_recombination(&zipper.container, &win, &algebra) {
        // Regime 1 — Pure Balanced Window (`!IMPURE_SHAPE` & neutral Dyck & no depth-0 barrier):
        //   (`IMPURE_SHAPE` = `HAS_ENV_WRITE | DELIMITED_ARGS | HAS_GROUP_SPLIT | HAS_CONTAINER_STATE`)
        Recomb::BalancedWindow => { /* parse `dirty_atoms`, join B-trees in O(log N) */ }

        // Regime 2 — Right-Biased Unclosed-Opener Horizon (Suffix Live Typing Fix!):
        //   Requires `!IMPURE_SHAPE`, `algebra.dyck.closes.is_empty()`,
        //   `algebra.dyck.opens` non-empty, and `win.right.is_empty()`.
        Recomb::UnclosedTailHorizon => { /* parse tail horizon, join onto `win.left` in O(log N) */ }

        // Regime 3 — Row-Granular `BodyStructure::Grid` Slice (`!IMPURE_SHAPE`, neutral `{..}`/`\begin..\end`,
        //   splitting rows strictly at brace-depth-0 `\\` / `\cr` separators!):
        Recomb::GridRowSlice => { /* split grid row B-tree, reparse affected row(s) in O(log M) */ }

        // Regime 4 — Impure/Delimited Macro, `GroupSplit` `\over`, `HAS_CONTAINER_STATE` (`bussproofs`
        //   `\AxiomC`..`\DisplayProof`, `\cellcolor`, `\tag`), or Crossed Container Delimiter:
        Recomb::AscendContainer => { /* pop 1 zipper frame and retry at parent container */ }
    }
}
```

### 5.3 Entry-Style `ParseCache`, `EnvDelta` Replay, Container-State Guard & Exact `EnvEpoch`

* **Keyed on Chunk Entry `ScopeStyle` + Structural Collision Verification + `EnvDelta` Replay**: `ParseCache` keys on `(chunk.hash128, LexMode, chunk_entry_style)` as a hash bucket and **always** confirms `Arc::ptr_eq(&entry.green, candidate) || entry.green == candidate` (iterative `PartialEq`) plus `budget.can_reuse(&entry.cost) && depth + entry.max_rel_depth <= MAX_NESTING` (`lower.rs:531-534`) before accepting a hit. On a hit, `Host` replays:
  1. `entry.sem_items: Arc<[SemanticItem]>`, `entry.exit_style: ScopeStyle`, `entry.cost`, and parent-relative `Notice` / `SymbolTable` records; and
  2. **`entry.env_delta: Option<Arc<ChunkEnvDelta>>`** (`None` $O(1)$ fast path for declaration-free chunks), merging both `local_delta` (unbraced chunk-level `\def`/`\newcommand`/`\let` visible to subsequent chunks in the same group) and `global_delta` (`\gdef`, `\xdef`, `\global\def`, `\global\let`, `\definecolor`, `\require`, `autoload`, `\setOptions`, `\mathtoolsset`, `\newtagform`/`\usetagform`, matching `lower.rs:537-552`) into `Host.env` (bumping `EnvEpoch` when non-empty) so downstream chunks observe identical bindings!
* **Container-State Exclusion at Chunk Level, Full Reuse at Closed Containers (`NodeFlags::HAS_CONTAINER_STATE`)**: Unbraced `SyntaxChunk`s flagged with `HAS_CONTAINER_STATE` (`bussproofs` `\AxiomC`..`\DisplayProof`, `colortbl` `\cellcolor`/`\rowcolor`, `\tag`/`\raisetag`) **bypass chunk-level `ParseCache` lookup and insertion**, always executing against and mutating the live `GroupFrame` / `RowFrame` accumulator when their owning container reparses (while pure-math sibling chunks `!HAS_CONTAINER_STATE` in the same group still hit `ParseCache` in $O(1)$!). `HAS_CONTAINER_STATE` clears when the owning `GroupFrame` / `RowFrame` closes, so complete `\begin{prooftree}...\end{prooftree}`, `{ \AxiomC{A}...\DisplayProof }`, and grid-row `SyntaxNode`s remain 100% cacheable.
* **Exact `(session_id, EnvEpoch)` + CoW `Arc::ptr_eq` Witness**: `ParseCache` lives in `&mut Session` / `&mut Document` (keeping `Snapshot: Send + Sync` with zero `Cell`). Matching `(env.session_id, env.epoch) == (entry.verified_session_id, entry.verified_epoch)` validates `BindingEnv` in **$O(1)$ (zero collision risk)**; otherwise `CompactReadSet::matches_exact(env)` checks `(NamespaceId, SymbolId)` probes via `Arc::ptr_eq` / exact payload equality.

### 5.4 Parse-Stage vs. End-to-End Keystroke Complexity & Boundary-Exact `ChunkedRow`

| Edit Scenario (`N` terms, `M` rows; unchanged `exit_style` / `env_delta`) | Parse + Stage-2 Lowering Cost | Stage-3 Layout (`compose`) Cost | Flat FFI `RenderTape` (`emit_tape` + `diff`) |
|---|---|---|---|
| **Prefix edit** (`x_0 + ` at byte `0`, `N = 2,000`) | **$O(\log N)$** (`TextRope` + B-tree + `EnvEpoch` $O(1)$) | **$O(\log N)$** with persistent `ComposedRowTree`* ($O(N)$ when `max_width` Knuth-Plass active) | $O(N_{\text{cmds}})$ linear flat-array write (`~200k` ir @ 200 terms) |
| **Middle edit — braced** (`x_{500}` inside `{...}`) | **$O(\log N + |\text{scope}|)$** | **$O(\log N + |\text{scope}|)$** (`MemoSlot` + `ComposedRowTree`*) | $O(N_{\text{cmds}})$ linear flat-array write |
| **Middle edit — flat sum** (`a_500` in `a_1 + ... + a_2000`) | **$O(\log N + B)$** ($B \le 32$ leaf chunk) | **$O(\log N + B)$** via persistent `ComposedRowTree`* | $O(N_{\text{cmds}})$ linear flat-array write |
| **Suffix edit — unclosed typing** (`\frac{\sqrt{x + ` at tail) | **$O(\log N + |\text{tail}|)$** (`0` left bytes re-lexed) | **$O(\log N + |\text{tail}|)$*** | $O(N_{\text{cmds}})$ linear flat-array write |
| **Grid row/cell edit** (row 25 of $50 \times 4$ `align`) | **$O(\log M + |\text{row}|)$** | **$O(M \cdot C)$** Tier-2 column solver; **`1` cell** Tier-1 composed (`199` reused) | $O(N_{\text{cmds}})$ linear flat-array write |
| **Document edit** (formula #12 of 300 in `Document`) | **$O(\log n_{12})$** (`1` formula parsed; `299` untouched) | **`1` formula** composed when $\Delta_{\text{eq}} = 0$ and labels unchanged | **`1` formula** tape emitted (`299` tapes untouched) |

*\*Sublinear $O(\log N)$ Boundary-Exact `ChunkedRow` & `ComposedRowTree` (`Bin -> Ord`, `\nonscript` & `\mathchoice` Preservation)*: In `compose_row_sequence_ext` (`src/compose/rules.rs:2544-2781`), cross-item row state consists solely of `(active_ctx, non_script_next: bool, prev_atom_class)`: `followed_by_closer` (`right_blocks_bin`) inspects **only the raw `first_class`** of the next non-glue atom (`None | Some(Rel | Close | Punct)` — zero leftward cascade), `preceded_by_non_operand` (`left_has_operand: bool`) propagates left-to-right as a **2-bit boolean transfer function** (`BinTransducer ∈ {ConstFalse, ConstTrue, Id, Not}`), and `\nonscript` (`rules.rs:2613, 2680-2683`) propagates `non_script_in -> non_script_out` to suppress an immediately following script-level glue item (`x^{a\nonscript\mskip 9mu b}`). The chunk builder avoids splitting directly after a bare `\nonscript`, **and** every `SyntaxChunk` leaf / B-tree internal node maintains the associative monoid summary `(first_raw_non_glue, transducer, non_script_xfer)` (indexed by `MathLevel` when `MathChoice` is present, `rules.rs:2619`): any chunk with a non-`Bin` non-glue atom synchronizes `BinTransducer` (`<= 1` right-chunk flip), `(non_script_in, left_has_operand, right_blocks_bin)` resolves in **$O(\log N)$**, leaf `ComposedChunk`s key in `ComposeCache` on `(chunk_ir_hash128, level, cramped, scale, ink, non_script_in, left_has_operand, right_blocks_bin)` (storing `(first_eff_class, first_atom_style, first_atom_scale, last_eff_class)` for exact Rule-20 `inter_atom_mu` boundary spacing), and Stage 3 mirrors the $B = 32$ B-tree as persistent relative-offset `ComposedRowTree` internal `SubFrame` nodes — updating in strict **$O(\log N + B)$** with layout **bit-identical** to unchunked `compose_row_sequence_ext`!

### 5.5 Multi-Formula `Document` Incremental Propagation DAG

Each `FormulaSlot` in `Document` tracks **three independent channels** (committing `env_at_first_error` in strict mode and `env_after_recovered` in live editor mode):

1. **`BindingEnv` Channel (`env_out`)**: Downstream `slot[j]` (`j > k`) re-lowers only if `slot[j].union_read_set` intersects changed `(NamespaceId, SymbolId)`s or newly activated packages.
2. **Equation Counter Channel (`eq_counter_in -> eq_counter_out`, `consumes_eq_counter: bool`)**: Tracked independently of symbol reads. When $\Delta_{\text{eq}} \ne 0$, every downstream `slot[j]` with `consumes_eq_counter == true` updates `eq_counter_in` and re-runs Stage-3 `equations::display` layout (zero re-parsing), adding any renumbered `\label`s to `changed_labels`.
3. **Label Cross-Reference Channel (`exported_labels` ↔ `referenced_labels`)**: Any formula referencing a `SymbolId` in `changed_labels` re-runs Stage-3 layout (zero re-parsing).

---

## 6. Generic Zero-I/O LSP Layer (`src/lsp/`) & `crates/formula-lsp`

`src/lsp/` implements all 16 LSP 3.17 capabilities on `Session` and `Document` with zero hardcoded command-name switches:

* **Diagnostics (`notices`, `revision`)**: Streams `DiagOrigin::Strict` and `DiagOrigin::Recovery` notices with `RelatedSpan`s and `Fix`es; pull diagnostics return collision-free `resultId = format!("v{}:{}", doc.version, doc.revision())`.
* **Completion & Call Help (`complete`, `help`)**: `RedCursor` resolves `(SyntaxNode, active SlotSpec)` in $O(\log N)$ — completing `NamespaceId` definitions (`\label`s with `(3)` preview, matching open `\begin{name}` ranked #1 inside `\end{|}`), `KeyVal` schemas, and mode-valid macros/`ElementSpec`s with slot-generated snippets (`\frac{$1}{$2}`) and `\require{pkg}` `additionalTextEdits`.
* **Hover with Expansion Trace & Instant Subtree SVG (`hover`)**: Combines `ElementSpec::doc`, `DefRecord` + 1-step/full `ExpansionRecord` traces, optional `element.lsp.on_hover`, and an **inline `data:image/svg+xml` preview** rendered directly from the hovered node's cached `Arc<SemanticNode>` via `compose_root` + `crate::svg::to_svg`.
* **Lexical Navigation & Safe Rename (`definition`, `references`, `rename`, `occurrences`, `paired`)**: Driven by `SymbolTable` (`DefId` ↔ `RefId` across all 7 `NamespaceId`s, respecting group shadowing vs. `\global`/`\gdef`) + `on_linked_ranges` for simultaneous `\begin{env}` ↔ `\end{env}` editing.
* **Chunk-Delta Tokens, Outline, Actions, Formatter, Folds, Swatches & Hints (`tokens*`, `outline`, `actions`, `format`, `folds`, `expand`, `swatches`, `hints`)**: Iterative $O(1)$-stack worklist passes diffing unchanged `SyntaxChunk` `Arc` pointers (`Arc::ptr_eq`) in $O(\log N + |\Delta|)$.

---

## 7. Static Guardrails, Non-Breaking Migration Roadmap & Exact Verification Gates

### 7.1 Compile-Time & Automated CI Guardrails (`tests/architecture_audit.rs`)

1. **Zero-Leak Compile-Time Boundary**: `Host` fields and `parse::core::*` modules are `pub(in crate::parse::core)`; `parse::core` and `src/lsp/` cannot import `parse::elements::*`.
2. **Automated Source Audit (`tests/architecture_audit.rs`)**:
   * Forbids `unsafe`, mutable `static` / `OnceLock` / `LazyLock` / `thread_local!`, `reconstruct_text`, and `is_strict` under `src/parse/elements/`.
   * Forbids hardcoded TeX command branches (`"\\frac"`, `"\\verb"`, `"\\over"`, `"\\ce"`, `"align"`, `"array"`) under `src/parse/core/` and `src/lsp/`.
   * Enforces `zero_g_j_y_public_identifier_audit` (`tests/incremental.rs:470`) across `document.rs`, `lsp/mod.rs`, and all FFI/UniFFI/WASM exports.

### 7.2 Five-Phase Non-Breaking Migration Roadmap (`main` Always Green)

`src/parse/` is built and differential-tested **in parallel** during Phases 1–2 so `main` stays 100% green at every commit, followed by an **atomic cutover and legacy deletion** in Phase 3:

| Phase | Deliverables & Switch Point | CI Gate on Merge (`main` stays 100% operational) |
|---|---|---|
| **Phase 1: Parallel `parse::core` Kernel** | Land `src/parse/{element, host, tree, symbol, notice}.rs` and `src/parse/core/{rope, lexer, cursor, dyck, incremental, env, cache, sink, driver}.rs` alongside existing `cst.rs` + `semantic/`. | Unit tests + 200,000-level `2 MiB`-stack iterative `Drop`/`Eq` tests; existing APIs untouched (`0%` Callgrind / WASM size delta). |
| **Phase 2: Core TeX & `amsmath` Elements + Differential Harness** | Land `groups` (`etex.ch` `[48.1191]` `\middle`), `modifiers`, `fractions`, `radicals_accents`, `symbols_switches`, `boxes`, `text` (`\verb`), `defs`, `refs_tags`, and `grids` under `src/parse/elements/`, and add `\left(\scriptstyle a\middle|b\right)` to `docs/mathjax-architecture.md` §Departures. | Differential test asserts unified `parse_full` (`first_strict_error()`, `LoweredProgram`, lossless `SyntaxNode`, and `RenderTape`) matches `main` across base + `ams` records of `suite.tsv` and `layout/formulas.tsv`, plus `etex.ch` `[48.1191]` `\middle` scoping tests. |
| **Phase 3: Extension Elements, Atomic Cutover & Legacy Deletion** | Land `mathtools`, `physics`, `mhchem` (`ProvenanceBuf` splice), `bussproofs`, `amscd`, `pkg_control`, and `Document`. **Atomically switch** `render_latex*`, `render_document*`, `render_latex_segments`, `compile_math`, and `Session` to `src/parse/` (aligning `tests/incremental.rs` #57 & `tests/render.rs:2769` to `etex.ch` `[48.1191]`), **and delete `src/cst.rs` (2,702 lines) and `src/semantic/` (45,250 lines) in the same PR**. | Full `suite.tsv`, `layout/formulas.tsv`, `mhchem/cases.tsv`, `100` SVG snapshots, all 5 platform SDKs, `.wasm` release binary size check, and Callgrind `--callgrind-limits='ir=1%'` vs. `main`. |
| **Phase 4: Generic `src/lsp/` Methods & Host Bindings** | Expose `complete`, `help`, `hover` (+ inline SVG), `definition`, `references`, `rename`, `tokens*`, `outline`, `actions`, `format`, `folds`, `expand`, `occurrences`, `paired`, `swatches`, `hints` on `Session` & `Document` across Rust, C ABI, UniFFI, C#, and WASM. | Binding smoke tests (`tests/c/smoke.c`, Swift, Kotlin, .NET, Playwright Web editor) + `zero_g_j_y_public_identifier_audit`. |
| **Phase 5: `crates/formula-lsp` Binary & Keystroke Fuzz Target** | Ship `crates/formula-lsp` stdio server binary and `fuzz/fuzz_targets/parse_incremental_lsp.rs` fuzzing arbitrary local edits + all 16 LSP queries at every keystroke. | `cargo-fuzz` corpus seed sweep. |

### 7.3 Exact Repository Acceptance, Binary-Size & Fuzz Gates

1. **MathJax 4.1.3 Testsuite Parity & Departures Governance**:
   * On all **`2,910` of `2,949` inputs** in `crates/formula-core/testdata/mathjax-suite/suite.tsv`, unified `parse_full` (`first_strict_error()` and `LoweredProgram`) matches MathJax 4.1.3 identically except for the **`45` recorded departures** in `crates/formula-core/testdata/mathjax-suite/differences.tsv`.
   * **Departures Rule**: `differences.tsv` may only stay unchanged or shrink; any intentional behavioral departure from MathJax 4.1.3 (with `main`'s `\over` and `\*withdelims`/`\choose` scoping now recorded at `docs/mathjax-architecture.md:276-277` alongside `x'\rm^2` at `:192`, and `\left(\scriptstyle a\middle|b\right)` added in Phase 2) must be justified by primary TeX / LaTeX sources (*The TeXbook*, `tex.web`, `etex.ch`, `.dtx` / `.sty`) and recorded in `docs/mathjax-architecture.md` §Departures in the same PR.
2. **XeTeX Layout, `mhchem` & Gallery Snapshot Parity**:
   * All **`189` formulas** in `crates/formula-core/testdata/layout/formulas.tsv` match XeTeX except the recorded entries in `testdata/layout/differences.tsv`.
   * All **`3,073` cases** in `crates/formula-core/testdata/mhchem/cases.tsv` (and `165,144` generated `scripts/mhchem/cases.mjs` inputs) and all **`100` SVG snapshots** in `crates/formula-core/tests/snapshots/` pass unchanged.
3. **Callgrind (`gungraun`) Instruction Gate & `wasm32` Release Binary Size Gate**:
   * Cold batch benchmarks (`benches/render.rs`) pass `--callgrind-limits='ir=1%'` against `main`.
   * Release `formula_core_wasm_bg.wasm` (`wasm32-unknown-unknown`) byte size is measured and gated against `main` (verifying `1×` single-codegen unified `FullBuilder` avoids duplicate grammar bloat, expected net reduction once duplicate legacy strict/non-strict lowerers are deleted in Phase 3).
   * Incremental benchmarks verify sublinear scaling at size $N$ vs. $4N$ across prefix, flat-middle, unclosed-tail (`\frac{\sqrt{x + `), grid-row (`50 × 4` `align`), and 300-formula `Document` edits.
4. **50,000-Step Differential Equivalence Corpus & Fuzz Gate**:
   * Incremental `Session` / `Document` outputs must match cold compilation bit-for-bit on `RenderTape` (`FCTP`), `Notice`s, `SymbolTable`, and `TokenSpan`s across traces covering:
     * Style-switch, `\nonscript`, `\mathchoice` & `GroupSplit` / `\middle` boundary cases: `{\displaystyle a \over b}`, `{\large a \over b}`, `{a \large b \over c}`, `{\color{red} a \over b}`, `{a \color{red} x \over y}`, `{\color{red} a \choose b}`, `{\color{red} x \atopwithdelims() y}`, `\left(\color{red} a \middle| b\right)`, `\left(\color{red} a \right)`, `\left(\rm a \middle| b\right)`, `\left(\large a \middle| b\right)`, `\left(\scriptstyle a \middle| b\right)`, `x^{a_1 + \cdots + a_n \nonscript\mskip 9mu b}`, `a_1 + \cdots + a_n \mathchoice{+}{=}{+}{=} b`;
     * Prime, script & `ScopeSwitch` interaction: `x'^2`, `x'\rm^2` (`DoubleExponent`), `x''_1^2` (`DoubleExponent`), `x^2'` and `x'_1'` (`DoubleExponentPrime`), `a\limits_0` (`MisplacedLimits`);
     * In-brace vs. depth-0 grid breaks: `\begin{array}{c} {a \\ b} \end{array}`, `\begin{array}{c} {a \\ b \end{array} c}`, `\begin{array}{c} {a \\ \undefinedcs \end{array}`, `\begin{array}{cc} {a & b} \end{array}`;
     * Long-range delimited `\def`, multi-arg macros, cached `EnvDelta` replay & `HAS_CONTAINER_STATE` proofs: inserting/deleting `\stop` in `\def\x#1\stop{[#1]} \x a b c \stop d`, editing across 9-arg `\newcommand\f[9]`, `ParseCache` `EnvDelta` replay across `{\gdef\x{1}} + a_1 + \cdots + a_n + \x` and `\def\x{1} + a_1 + \cdots + a_n + \x`, multi-chunk unbraced `bussproofs` edits (`\AxiomC{A} + a_1 + \cdots + a_n + \UnaryInfC{B}\DisplayProof`), and optional-lookahead seams (`\newcommand\opt[1][d]`, `\sqrt`, `\DeclarePairedDelimiter`, `physics` `\sin(x)`);
     * Macro/let delimiter & barrier aliases: `\newcommand{\lp}{\left(}`, `\let\lb=\left`, `\def\a{\over}`, `\newcommand\amp{&}`, `\def\b{\begin{array}{c}}`, `autoload`, `\verb|{|`, and `\ce{$\longrightleftharpoons$}`.

---

## 8. Open Review Decisions

1. **`crates/formula-lsp` Wire Types**: Implement lean internal LSP 3.17 JSON-RPC request/response structs using existing workspace `serde` + `serde_json` (zero new dependencies in `Cargo.lock`), or add `lsp-types` restricted strictly to `crates/formula-lsp` (never `formula-core`)?
2. **Stage-3 `ComposedRowTree` Threshold**: Enable persistent $B = 32$ `ComposedRowTree` `SubFrame` caching (§5.4) for all unbraced `Row` sequences with `> 32` items when `max_width.is_none()`, or gate behind `Session` / `Document` live-editing mode so batch `Frame` trees keep identical flat `Row` depth?
3. **Optional Render-Only Cargo Feature Flag**: If embedders who only call `render_latex*` want `src/lsp/` query code compiled out completely, gate `src/lsp/` behind a default-enabled Cargo feature (`editor`) while keeping the single unified `FullBuilder` parse kernel.
