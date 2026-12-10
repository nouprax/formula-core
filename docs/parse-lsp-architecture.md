# Unified Parse & LSP Architecture: Zero-Leak Core & Element-Hook Blueprint

Status: **code-level architectural blueprint** unifying Stage 1 (`src/cst.rs`), Stage 2 (`src/semantic/`), and `mhchem` splicing (`src/mhchem/`) into a single **Syntax-Agnostic Parse Kernel (`parse::core`) + Self-Contained Stateless Syntax Elements (`parse::elements`)**.

One unified parser — monomorphized over a zero-cost [`ParseSink`](#23-compile-time-parsesink-monomorphization-zero-lsp-overhead-in-batch-mode) (`BatchSink` for one-shot rendering, `FullSink` for stateful editing and LSP) — serves as the **sole source of truth** for:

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

## 2. Clean-Slate Architecture, Zero-Cost Sinks & Naming Conventions

### 2.1 Nine Architectural Invariants (`INV-1` .. `INV-9`)

| Invariant | Mandate | Structural & Compile-Time Enforcement |
|---|---|---|
| **`INV-1` Single Grammar & Scheduler, Monomorphized `ParseSink`** | Batch rendering (`render_latex*`, `render_document*`, `render_latex_segments`) and stateful editing/LSP (`Session`, `Document`) execute the **exact same** scheduler and `Element` hooks, parameterized over `S: ParseSink` (`BatchSink` vs. `FullSink`). `is_strict()` does not exist; `BatchSink` incurs **zero** green-tree, hashing, or LSP allocation overhead. | Monomorphized `Host<'a, 's, S: ParseSink>`; differential test enforces `BatchSink == FullSink.strict_projection()`. |
| **`INV-2` Syntax-Agnostic Kernel & Build-Time Tables** | `parse::core` knows **zero** specific TeX command names, environment headers, or package enums. Syntax nodes store `(ElementId(u16), RoleTag(u8))` resolved against a compile-time `&'static ElementRegistry` with build-time perfect-hash lookup and a per-instance `PkgMask(u64)` bitset (zero `OnceLock`/`LazyLock` globals). | `parse::core` imports nothing from `parse::elements`; build-time generated `element_index_data.rs`. |
| **`INV-3` Core as Sole Owner, Scheduler & `stack::Calls` Driver** | Only `parse::core` owns `TextRope`, `AtomScanner`, `CoreCursor`, `SpliceStack`, `GroupFrame` stacks, `SyntaxChunk` B-trees, `ParseCache`, `BindingEnv`, and `BudgetLedger`. Element hooks access Core strictly via concrete `&mut Host<'a, 's, S>` (`pub(in crate::parse::core)` fields — 100% static inlining, zero `dyn` vtable cost) and recurse via `src/stack.rs` (`Calls` / `Arena`). | Private fields on `Host`; `MAX_NESTING = 800` counts logical TeX nesting levels; iterative $O(1)$-stack `Drop` & worklist walks everywhere. |
| **`INV-4` Self-Contained Stateless Elements Covering Full TeX Algebra** | Every construct is a `const ElementSpec` declaring one of TeX's four exact roles — `Atom`, `NucleusModifier` (`^`, `_`, `'`, `\limits`), `ScopeSwitch` (`\color`, `\bf`, `\displaystyle`), or `GroupSplit` (`\over`, `\choose`) — plus Core-owned scoped container state (`host.group_state_mut::<T>()`). Elements own **zero** mutable state, buffers, lexers, or side stacks. | `#![forbid(unsafe_code)]` and zero static state in `parse::elements`. |
| **`INV-5` Zero Re-Lexing Round-Trips & Provenance `SpliceFrame`s** | Macros, `\newenvironment`, `array` `>{...}`/`<{...}` templates, `\DeclarePairedDelimiter`, `physics`, and `mhchem` (`mhchemParser` + `texify` + `MhchemReplacements` augmented with `ProvenanceBuf`) push pre-tokenized `SpliceFrame`s onto `CoreCursor` preserving user byte spans. | `AtomScanner` private to `parse::core::lexer`; zero mid-lowering `reconstruct_text() + parse_cst()` calls. |
| **`INV-6` Persistent `TextRope` & Position-Independent Green B-Trees** | Source text lives in an `Arc`-shared $B = 32$ `TextRope` (`<= 1024`-byte leaves summarizing `(byte_len, utf16_len, line_breaks)`), giving $O(1)$ snapshot cloning, sublinear prefix/middle/suffix edits without full-buffer `memmove`, and built-in $O(\log N)$ UTF-8 ↔ UTF-16 conversion. Green nodes/chunks store only parent-relative `u32` lengths. | Zero absolute byte offsets in green trees ($O(1)$ prefix-shift immunity). |
| **`INV-7` Macro-Aware & Raw-Span-Safe $O(\log N + |\Delta|)$ Incremental Parse** | Dirty-window boundaries respect `NodeFlags::OPAQUE_LEX` (`\verb`, `%`, `\ce`, plain `\text`) and container `LexMode`, and classify Dyck/barrier/split behavior against **`BindingEnv` + `ElementRegistry`** (never static registry alone), with Right-Biased Unclosed Horizon and `BodyStructure::Grid` row B-trees. | Verified by 50,000-step macro/let/autoload/unbalanced differential fuzzing against cold parse. |
| **`INV-8` Collision-Verified Cache, Exact `EnvEpoch`, Zero New Runtime Deps** | Cache hits on `hash128` buckets are always verified via `Arc::ptr_eq` or iterative structural `PartialEq`. `BindingEnv` uses exact monotonic `(session_id, epoch: u64)` + CoW `Arc::ptr_eq` verification in `&mut ParseCache` (zero hash-collision aliasing, zero interior mutability on `Send + Sync` snapshots). `formula-core` adds **zero** new runtime dependencies. | `Cargo.toml` audit (`ttf-parser` + optional `serde` only). |
| **`INV-9` Unified Single-Word Public API (Zero `g/j/y` Identifiers)** | Consolidates onto existing `Session` (single formula), `Document` (multi-formula), and `Snapshot` (layout + optional syntax view), exposing concise single-word methods across Rust, C, Swift, Kotlin, C#, and TypeScript/WASM with zero `g`, `j`, or `y` letters in audited public identifiers. | Enforced by `zero_g_j_y_public_identifier_audit` in `tests/incremental.rs`. |

### 2.2 Ownership & Dataflow Topology

```mermaid
flowchart TB
    subgraph Kernel["1. Syntax-Agnostic Kernel (src/parse/core/) — CLOSED TO SYNTAX CHANGES"]
        ROPE["TextRope (B=32, <=1 KiB leaves: byte_len + utf16_len + line_breaks)"]
        CUR["AtomScanner + CoreCursor + Provenance SpliceStack"]
        HOST["Concrete Host&lt;'a, 's, S: ParseSink&gt; on stack::Calls Arena"]
        GRP["Core-Owned GroupFrame / RowFrame Stack (ScopeStyle + GroupSplit + Typed State Slots)"]
        BTREE["SyntaxChunk B-Tree (B=32, Opaque-Lex & BindingEnv-Aware Dyck Horizon)"]
        ENV["CoW BindingEnv (PkgMask u64 + EnvEpoch u64 + CompactReadSet)"]
        ROPE --> CUR --> HOST
        HOST <--> GRP
        HOST <--> BTREE
        HOST <--> ENV
    end

    subgraph Elements["2. Self-Contained Stateless Elements (src/parse/elements/) — ADD SYNTAX HERE ONLY"]
        IDX["Build-Time ELEMENT_INDEX (Perfect Hash + FastDispatch Leaf Table)"]
        SPEC["const ElementSpec { role, algebra, slots, doc, hooks, lsp }"]
        IDX --> SPEC
    end

    HOST -- "Static inline FastDispatch or async/sync hook(&mut Host)" --> SPEC
    SPEC -- "Calls Host methods; zero owned state or side stacks" --> HOST

    HOST -- "S = BatchSink (zero green/LSP allocs)" --> BATCH["LoweredProgram + First Strict Error\n(render_latex*, render_document*, ir <= 1% gate)"]
    HOST -- "S = FullSink (lossless green B-tree + bindings)" --> FULL["ParsedFormula attached to Snapshot\n(Session & Document)"]

    BATCH --> COMP["Stage 3: compose / equations / linebreak -> Snapshot -> RenderTape (FCTP / FCGO)"]
    FULL --> COMP
    FULL --> LSP["Generic LSP Query Layer (src/lsp/) & Server (crates/formula-lsp/)"]
```

### 2.3 Compile-Time `ParseSink` Monomorphization (Zero LSP Overhead in Batch Mode)

To prevent cold batch rendering (`render_latex`, `render_document`) from paying a single instruction for green syntax trees, 128-bit node hashes, trivia tokens, `SymbolTable`, or `SemanticToken` runs while maintaining **strictly one parser implementation**:

```rust
// crates/formula-core/src/parse/core/sink.rs

pub trait ParseSink {
    const BUILD_SYNTAX_TREE: bool;
    const ABORT_ON_FIRST_STRICT_ERR: bool;

    type NodeMarker: Copy;
    type TokenHandle: Copy;

    fn open_node(&mut self, elem: ElementId, role: RoleTag, mode: LexMode) -> Self::NodeMarker;
    fn push_token(&mut self, role: RoleTag, class: SemTokClass, span: RelSpan);
    fn close_node(&mut self, m: Self::NodeMarker, sem: Option<&Arc<SemanticNode>>);
    fn record_def(&mut self, def: DefRecord);
    fn record_ref(&mut self, r: RefRecord);
    fn record_expansion(&mut self, exp: ExpansionRecord);
}
```

* **`BatchSink` (`BUILD_SYNTAX_TREE = false`, `ABORT_ON_FIRST_STRICT_ERR = true`)**:
  All six trait methods are `#[inline(always)]` empty `()` no-ops (`type NodeMarker = ();`). Because current `main` (`compile_cst_strict`) allocates and hashes a full `Arc<CstNode>` tree only to flatten and discard it immediately (`flatten_cst_for_strict`), `BatchSink` actually performs **fewer** allocations and instructions than `main`, easily satisfying CI's `--callgrind-limits='ir=1%'` gate. Halting immediately on the first strict error also guarantees post-error `\def`, `\gdef`, `\label`, or `\require` tokens are never executed in batch `render_document*`.
* **`FullSink` (`BUILD_SYNTAX_TREE = true`, `ABORT_ON_FIRST_STRICT_ERR = false`)**:
  Materializes the lossless `SyntaxNode` B-tree, `NodeSemanticIndex`, `SymbolTable`, `RelSemToken` runs, and both `DiagOrigin::Strict` and `DiagOrigin::Recovery` notices for `Session`, `Document`, and `crates/formula-lsp`.

### 2.4 Public Naming & Zero-Deps Policy (`Session`, `Document`, `Snapshot`)

1. **Unified Public Handles & Zero-`g/j/y` Naming (`INV-9`)**:
   Instead of introducing parallel `ParseSession` / `DocumentSession` / `ParseSnapshot` / `LspEngine` / `EngineConfig` types (which fragment the FFI surface and contain forbidden `g`/`j`/`y` letters), public APIs unify onto:
   * **`Session`** (`src/session.rs`): Single-formula stateful live editor owning `TextRope`, `ParseCache`, `ComposeCache`, ping-pong `RenderTape`s, and the current **`Snapshot`** (which carries both `Frame` layout and `ParsedFormula` syntax/symbol tables).
   * **`Document`** (`src/document.rs`): Multi-formula incremental coordinator (matching `Renderer::document`) owning `Vec<FormulaSlot>` with cross-formula `BindingEnv`, equation-counter, and `\label` ↔ `\ref` early-cutoff propagation.
   * **Audited Public Editor/LSP Types & Single-Word Binding Methods** (zero `g`, `j`, `y` across all Rust/FFI/UniFFI/WASM public identifiers):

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

2. **Runtime Dependency Policy (`INV-8`)**:
   * **`crates/formula-core`**: **Zero new runtime dependencies** (`ttf-parser` + optional `serde` only). Small inline buffers use a safe 50-line in-crate `InlineSlice<T, const N: usize>` modeled on existing `CompactText` (`src/cst.rs:135-183`), and optional slices use `Option<Arc<[T]>>` (`None` = 8 bytes, zero heap alloc).
   * **`crates/formula-lsp`**: Uses existing workspace `serde` + `serde_json` (`Cargo.toml:19-20`) over a synchronous `std::io::{BufRead, Write}` `Content-Length` JSON-RPC 2.0 loop — **zero async runtime (`tokio`), zero `tower-lsp`, and zero `lsp-types` dependency required** (whether to adopt `lsp-types` vs. lean internal wire structs is isolated in [§8 Open Decisions](#8-open-review-decisions)).

### 2.5 Repository File Layout

```text
crates/
├── formula-core/src/
│   ├── parse/                          # Replaces src/cst.rs and src/semantic/ (atomic cutover in Phase 3)
│   │   ├── mod.rs                      # Internal entry points driving BatchSink & FullSink
│   │   ├── element.rs                  # ElementId, ElementRole, ElementSpec, SlotSpec, ElementHooks, ElementLspHooks
│   │   ├── host.rs                     # Concrete Host<'a, 's, S: ParseSink> & GroupFrame state API
│   │   ├── tree.rs                     # ParsedFormula, SyntaxNode, SyntaxChunk, RedCursor (iterative Drop/Eq)
│   │   ├── symbol.rs                   # NamespaceId, SymbolId, MacroShapeSummary, DefRecord, RefRecord
│   │   ├── notice.rs                   # ErrorId, DiagOrigin (Strict vs Recovery), Notice, Fix, TextEdit
│   │   ├── core/                       # SYNTAX-AGNOSTIC KERNEL (pub(in crate::parse::core))
│   │   │   ├── rope.rs                 # Persistent B=32 TextRope (bytes + UTF-16 + line summaries)
│   │   │   ├── lexer.rs                # Lossless AtomScanner parameterized by LexMode
│   │   │   ├── cursor.rs               # CoreCursor + Provenance SpliceFrame virtual stream
│   │   │   ├── dyck.rs                 # BindingEnv-aware & Opaque-Lex-safe incremental Dyck algebra
│   │   │   ├── incremental.rs          # B=32 SyntaxChunk split/join, prefix/mid/suffix/grid reparser
│   │   │   ├── env.rs                  # CoW BindingEnv, PkgMask(u64), EnvEpoch(u64), CompactReadSet
│   │   │   ├── cache.rs                # Collision-verified ParseCache (scope + chunk + mhchem splice)
│   │   │   ├── sink.rs                 # ParseSink trait: BatchSink (0-cost) & FullSink
│   │   │   └── driver.rs               # Core loop on src/stack.rs Calls + GroupFrame lifecycle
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

### 3.1 Four Exact TeX Algebraic Roles & Build-Time `FastDispatch`

Unlike expression languages where infix operators bind by Pratt precedence, TeX math lists (`tex.web` Parts 17–18, *The TeXbook* Ch. 17) have four distinct structural roles. `ElementRole` models them directly without distortion:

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
    /// Modifies the immediately preceding list item (`prev: Option<ListEntry>`), or synthesizes an
    /// empty nucleus if `prev.is_none()`: `^`, `_`, `'`, `\limits`, `\nolimits`.
    NucleusModifier,
    /// Mutates the enclosing `GroupFrame`'s `ScopeStyle` (`ink`, `font`, `bold`, `level`, `scale`, `hsize`)
    /// for all subsequent siblings until the enclosing group ends: `\color`, `\bf`, `\rm`, `\displaystyle`, `\large`.
    ScopeSwitch,
    /// Partitions the ENTIRE enclosing `GroupFrame` list into `(preceding_items, split_op, trailing_items)`
    /// at group close (`tex.web` `math_fraction`; at most one per group, else `AmbiguousUseOf`):
    /// `\over`, `\atop`, `\choose`, `\brack`, `\brace`, `\above`, `\*withdelims`.
    GroupSplit,
}

/// Hot-path inline dispatch stored directly in `element_index_data.rs` so single-char atoms,
/// symbol-table hits (`\alpha`, `\sum`), spaces (`\,`), and style switches execute WITHOUT an
/// indirect `fn` call or `stack::Calls` frame allocation (`ir <= 1%` Callgrind guarantee).
#[derive(Copy, Clone)]
pub enum ElementDispatch {
    FastSymbol { ch: char, class: SemAtomClass, sym_kind: SymKind },
    FastLargeOp { large: char, small: char, limits: SemLimits },
    FastSpace { dim: SemDim },
    FastStyleSwitch(StyleMutation),
    /// Synchronous leaf callback (no child recursion needed: e.g. `\ref`, `\label`, `\verb`, `\color`).
    Sync {
        batch: fn(&mut Host<'_, '_, BatchSink>, TriggerSite) -> Option<SemanticItem>,
        full: fn(&mut Host<'_, '_, FullSink>, TriggerSite) -> Option<SemanticItem>,
    },
    /// Straight-line recursive callback executed on `src/stack.rs`'s explicit heap `Calls` arena!
    Stacked {
        batch: for<'p, 'a, 's> fn(&'p mut Host<'a, 's, BatchSink>, TriggerSite) -> crate::stack::Frame<'p>,
        full: for<'p, 'a, 's> fn(&'p mut Host<'a, 's, FullSink>, TriggerSite) -> crate::stack::Frame<'p>,
    },
}
```

A single declarative macro `element_fn!(fn my_hook<S: ParseSink>(host: &mut Host<'_, '_, S>, site: TriggerSite) { ... })` stamps out the monomorphized `(batch, full)` pair from **one** generic function body (`async fn` wrapped in `host.calls().frame(...)` for `Stacked`, plain `fn` for `Sync`) — so element authors write **one straight-line function** with zero `step: u8` state machines and zero `regs: [u32; 5]` size ceilings!

```rust
// crates/formula-core/src/parse/element.rs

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
    pub barrier: BarrierMask,           // CELL_AMP | ROW_BRK | MIDDLE | OF
    pub body: BodyStructure,            // Inline | Sequence | Grid { cell_sep, row_sep }
    pub mutates_env: bool,              // `\def`, `\newcommand`, `\let`, `\definecolor`, `\require`, `\setOptions`
    pub opaque_lex: bool,               // `\verb` and raw-scanned payloads (`NodeFlags::OPAQUE_LEX`)
}
```

### 3.2 Concrete `Host<'a, 's, S>` & Core-Owned Scoped Container State

`Host<'a, 's, S: ParseSink>` is a concrete struct whose internal fields are `pub(in crate::parse::core)`. Every method is statically dispatched and inlineable. Crucially, `Host` owns the stack of active `GroupFrame`s and `GridRowFrame`s, providing **typed container-scoped extension state slots** so elements with cross-sibling state (`bussproofs`, `align` row tags, `colortbl`, `multline` shoves) store their state **inside Core's group/row frame** (automatically finalized and dropped when the group or row exits):

```rust
// crates/formula-core/src/parse/host.rs

pub struct Host<'a, 's, S: ParseSink> {
    pub(in crate::parse::core) calls: crate::stack::Calls,
    pub(in crate::parse::core) rope: &'a TextRope,
    pub(in crate::parse::core) cursor: CoreCursor<'a>,
    pub(in crate::parse::core) env: &'s mut BindingEnv,
    pub(in crate::parse::core) groups: Vec<GroupFrame>,
    pub(in crate::parse::core) logical_depth: u16, // Counts TeX groups/args ONLY (MAX_NESTING = 800)
    pub(in crate::parse::core) budget: BudgetLedger,
    pub(in crate::parse::core) sink: S,
    // ...
}

impl<'a, 's, S: ParseSink> Host<'a, 's, S> {
    // ── 1. Atomic Cursor & Opaque Raw-Span Scanning ──
    #[inline] pub fn lex_mode(&self) -> LexMode { /* ... */ }
    #[inline] pub fn peek_atom(&mut self, k: usize) -> Option<LexAtomView<'_>> { /* ... */ }
    #[inline] pub fn eat_atom(&mut self, role: RoleTag, class: SemTokClass) -> RelSpan { /* ... */ }
    pub fn scan_opaque_until(&mut self, rule: OpaqueScanRule, role: RoleTag) -> Result<RelSpan, Notice> { /* ... */ }

    // ── 2. Heap-Safe Nested Parsing via `src/stack.rs` (Increments `logical_depth` by TeX rules) ──
    pub async fn parse_math_field(&mut self, slot: &SlotSpec, caller_cs: &str) -> SemanticItem { /* ... */ }
    pub async fn parse_opt_bracket(&mut self, slot: &SlotSpec) -> Option<BracketSlice> { /* ... */ }
    pub async fn parse_group_until(&mut self, stop: StopCond, mode: LexMode) -> (Vec<SemanticItem>, StopOutcome) { /* ... */ }

    // ── 3. Group-Scoped Style Switches, Whole-Group Splits & Cross-Sibling Container State ──
    /// Mutates active `GroupFrame` style (`\color{red}`, `\bf`, `\displaystyle`, `\large`, `\hsize`)
    /// for all subsequent items in the current group; automatically restored on group exit.
    pub fn apply_scope_switch(&mut self, switch: StyleMutation);

    /// Records a TeX whole-group split (`\over`, `\choose`, `\above`) at the current item index
    /// of the active `GroupFrame`, emitting `ErrorId::AmbiguousUseOf` if one is already active.
    pub fn record_group_split(&mut self, spec: GroupSplitRecord) -> Result<(), Notice>;

    /// Accesses Core-owned per-group or per-row accumulator state keyed by type `T: GroupExtState`
    /// (`bussproofs` proof stack, `align` `RowTagSpec`, `colortbl` `\rowcolor`/`\cellcolor`, `\shoveleft`).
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

When multiple packages or user definitions declare the same trigger (for example, `\bra` in both `braket` and `physics`, or user `\renewcommand{\frac}`), `Host::resolve_control_seq` enforces MathJax 4.1.3's exact resolution order (`pkg_catalog.rs:30-119`):

1. **Frozen `@builtin@` Token**: Produced when `\let\alias=\prim` captures a built-in primitive at `\let`-time; resolves directly to the captured `ElementSpec` regardless of later `\def\prim` overrides.
2. **User `BindingEnv` (`NamespaceId::CONTROL_SEQ` / `ENVIRONMENT`)**: Group-local and global `\def`, `\gdef`, `\edef`, `\xdef`, `\newcommand`, `\renewcommand`, `\let`, `\DeclareMathOperator`, and `\DeclarePairedDelimiter` bindings shadow all package built-ins. An `\let\x=\undefined` tombstone stops lookup immediately and emits `UndefinedControlSequence`. Every lookup records a positive `Some(epoch_or_hash)` or negative `None` probe in `CompactReadSet`.
3. **Active Package Priority (`PrioritizedPkgOrder` + `PkgMask(u64)`)**:
   * `ELEMENT_INDEX` stores candidate `&'static ElementSpec`s for each trigger. Candidates whose `package` bit is set in `env.active_pkgs` compete by their active priority in `env.pkg_order`:
   * Host-configured extra packages (`RenderOptions::packages`) receive `ADDED_PRIORITY = -1`, overriding default packages (`DEFAULT_PRIORITY = 5`) — e.g., host-loaded `physics`'s `\bra` overrides default `braket`'s `\bra`.
   * Packages loaded dynamically in-formula via `\require{pkg}` or `autoload` append **after** already-active packages without usurping commands an earlier active package (such as `braket`) already owns.
4. **`autoload` Read-Triggers-Write Fallback**: If `autoload` is active and an unbound trigger maps to an unloaded package `P` (not disabled via `autoload: { P: [] }`), `Host` activates `P` (mutating `env.active_pkgs`, bumping `env.epoch`, and recording the probe in `CompactReadSet`) and dispatches to `P`'s `ElementSpec`.

### 3.4 Seven Complete `Element` Archetype Walkthroughs

#### 1. Prefix Command on `stack::Calls` (`\frac`, `\genfrac`) — Straight-Line `async`, Zero CPS Scratch
```rust
// crates/formula-core/src/parse/elements/fractions.rs

element_stacked!(async fn parse_frac<S: ParseSink>(
    host: &mut Host<'_, '_, S>,
    site: TriggerSite,
) -> Option<SemanticItem> {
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
    Some(SemanticItem::at(total_span, node))
});
```

#### 2. `ElementRole::NucleusModifier` (`^`, `_`, `'`, `\limits`, `\nolimits`)
Invoked with `prev: Option<ListEntry>` popped from the current math list tail:
* When `prev` is `None` (`^2` or `{}_1`), synthesizes an empty `SemanticKind::Placeholder` nucleus.
* Loops over consecutive `'`, `^`, `_`, `\limits`, `\nolimits`: coalesces adjacent primes (`x'^2` → `x^{\prime 2}`), rejects a second superscript after primes closed or a duplicate `^`/`_` with `DiagOrigin::Strict` `DoubleExponent` (`x'\rm^2`, `x^a^b`) / `DoubleSubscripts` (`x_a_b`), and validates `is_limits_capable_operator(&nucleus)` on `\limits`/`\nolimits` (emitting `MoveLimits` otherwise).

#### 3. `ElementRole::GroupSplit` (`\over`, `\atop`, `\choose`, `\above`)
* Calls `host.record_group_split(GroupSplitRecord { elem: ELEM_OVER.id, delim_open, delim_close, rule_dim, span })`.
* If a `GroupSplitRecord` is already set on the active `GroupFrame` (`a \over b \over c`), `record_group_split` emits `DiagOrigin::Strict` `ErrorId::AmbiguousUseOf` (`"Ambiguous use of \\over"`).
* Otherwise parsing continues normally to the end of the enclosing `{...}`, `\left..\right`, cell, or root, so `{a + 1 \over b c}` collects the **entire** `a + 1` list before `\over` as numerator and the **entire** `b c` list up to `}` as denominator!
* `ELEM_OVER.lsp.on_actions` offers the structural refactoring *"Convert `{num \over den}` to `\frac{num}{den}`"*.

#### 4. `ElementRole::ScopeSwitch` (`\color{red} x + y`, `\bf`, `\displaystyle`)
```rust
// crates/formula-core/src/parse/elements/symbols_switches.rs

element_sync!(fn parse_color_switch<S: ParseSink>(
    host: &mut Host<'_, '_, S>,
    _site: TriggerSite,
) -> Option<SemanticItem> {
    let m = host.open_node(ELEM_COLOR.id, ROLE_ROOT, host.lex_mode());
    host.eat_atom(ROLE_CMD, SemTokClass::BuiltinCommand);
    // Supports optional color model `\color[RGB]{255,0,0}` and named/hex `\color{red}`:
    if let Some(paint) = read_color_spec_into(host, ROLE_MODEL, ROLE_COLOR_VAL) {
        host.apply_scope_switch(StyleMutation::Ink(paint));
    }
    host.close_node(m, None);
    None // Declaration emits zero immediate box; enclosing GroupFrame tints trailing siblings `x + y`!
});
```

#### 5. Cross-Sibling Container State (`bussproofs` & Standalone `\fCenter`)
* **`ProofStack` in `GroupFrame`**: `\AxiomC{A}`, `\LeftLabel{L}`, `\RightLabel{R}`, `\dashedLine`, `\BinaryInfC{C}`, and `\DisplayProof` access `let st = host.group_state_mut::<ProofGroupState>();` owned by the enclosing `prooftree` environment or current TeX group. `\AxiomC` pushes a premise; `\BinaryInfC` pops two premises (or emits `BadProofTree` if `< 2` premises exist) and pushes a `SemanticKind::Inference`; `prooftree` exit or `\DisplayProof` drains `st` into `SemanticKind::ProofTree`.
* **Exact `\fCenter` Semantics**: Matching MathJax's `BussproofsMethods.FCenter` (`src/semantic/extra_pkgs.rs:1406-1407, 3285`), `ELEM_FCENTER` is an `ElementRole::Atom` no-op (`empty Row`) when evaluated in general math, while `\Axiom$...\fCenter...$` and `\UnaryInf$...\fCenter...$` scan their `$ ... $` token slice and split on the first top-level `\fCenter` control-word token into `(left_sequent, right_sequent)`.

#### 6. Opaque Raw-Scan (`\verb`) & Provenance-Preserving `mhchem` (`\ce`, `\pu`)
* **`ELEM_VERB` (`algebra.opaque_lex = true`)**: Calls `host.scan_opaque_until(OpaqueScanRule::VerbDelimiter, ROLE_BODY)` — zero `\verb` hardcoding in `AtomScanner`, and `NodeFlags::OPAQUE_LEX` prevents incremental dirty-window splitting inside `\verb|{|`!
* **`ELEM_CHEM_CE` (`elements/mhchem.rs`)**: Preserves the verified `mhchemParser` 4.2.1 state-machine translation (`mhchem/parser.rs`, `machines.rs`, `machines_data.rs`), `texify.rs`, and all 6 build-time `REPLACEMENTS` regexes (`mhchem/mod.rs:188-248`) — guaranteeing 100% parity when regexes match across generated and user-written TeX boundaries such as `\ce{$\longrightleftharpoons$}` and `\ce{A ->[$\longrightarrow$] B}`! Instead of returning a bare `String` for `parse_cst`, `texify` + `replace` write into a `ProvenanceBuf` tracking `(out_range -> SourceOrigin::User(RelSpan) | SourceOrigin::Synthetic(RelSpan))`, scan once into a cached `Arc<[TemplateToken]>`, and push a `SpliceFrame` onto `CoreCursor`.

#### 7. In-Scope Extension Walkthrough (`mathtools` `\DeclarePairedDelimiter{\norm}{\lVert}{\rVert}`)
Adding or extending an in-scope package command (e.g. `\DeclarePairedDelimiter` in `elements/mathtools.rs`):
1. Define `pub static ELEM_DECLARE_PAIRED_DELIM: ElementSpec` with `role: ElementRole::Atom`, `algebra.mutates_env = true`, and 3 `SlotSpec`s (`cmd`, `left_delim`, `right_delim`).
2. Its hook reads `\cmd`, `{left}`, `{right}`, pre-tokenizes `mathtools.dtx`'s starred (`\left...\right`) and sized (`\bigl...\bigr`) wrapper `TemplateToken` slice, and calls `host.define_symbol(NamespaceId::CONTROL_SEQ, ...)`.
3. Register `&ELEM_DECLARE_PAIRED_DELIM` in `PKG_MATHTOOLS.elements`. **Zero edits in `parse::core`, `compose`, or `lsp`** — incremental `CompactReadSet` invalidation, `\norm*{x}` macro expansion hover traces, go-to-definition from `\norm{x}` back to `\DeclarePairedDelimiter{\norm}`, and scoped rename work automatically.

---

## 4. `ParsedFormula`, Strict vs. Recovery Projections & Iterative `Drop`

When `FullSink` runs (in `Session` and `Document`), `Snapshot` attaches `Arc<ParsedFormula>`:

```rust
// crates/formula-core/src/parse/tree.rs

#[derive(Clone, Debug)]
pub(crate) struct ParsedFormula {
    pub rope: TextRope,
    pub syntax_root: Arc<SyntaxNode>,
    pub program: LoweredProgram,
    pub sem_index: Arc<NodeSemanticIndex>,
    pub symbols: Arc<SymbolTable>,
    /// Frozen CoW snapshot captured at the exact moment the FIRST `DiagOrigin::Strict` error occurred
    /// (`None` if zero strict errors occurred, in which case `env_after_strict() == &env_after_recovered`).
    /// Used by `render_document*` so post-error `\def`, `\gdef`, `\label`, `\require` NEVER leak!
    pub env_at_first_error: Option<BindingEnv>,
    /// Post-recovery environment used for best-effort live editor completion after a typo.
    pub env_after_recovered: BindingEnv,
    pub notices: Arc<[Notice]>,
    pub stats: StepStats,
}
```

### 4.1 Strict Error Ordering Fidelity vs. Multi-Error Recovery (`DiagOrigin`)

MathJax's recursive parser and live multi-error recovery differ sharply on **when** errors are detected inside nested structures (verified against MathJax 4.1.3):
* `\begin{array}{c} {a \\ b \end{array}` → MathJax allows `\\` inside `{...}` and throws `MissingBeginExtraEnd` (`"Missing \begin{array} or extra \end{array}"`) at `\end{array}`.
* `\begin{array}{cc} {a & b} \end{array}` → MathJax throws `Misplaced` (`"Misplaced &"`) immediately at `&` because `{` sits above the `Array` stack frame.

To preserve **100% MathJax strict error parity** while still giving LSP users rich multi-error recovery and cell isolation:

1. **`DiagOrigin::Strict { seq: u32, strict_offset: u32 }` vs. `DiagOrigin::Recovery`**:
   * `Host::emit_strict_error` assigns a monotonic `seq` (`0, 1, ...`) and records MathJax's exact `strict_offset`.
   * Inside a grid cell with an open `{`:
     * Encountering `&` emits `DiagOrigin::Strict` (`ErrorId::Misplaced`, `"Misplaced &"`, `strict_offset = amp_end`) and *then* auto-closes `{` locally (`DiagOrigin::Recovery` quick-fix on `{`) so remaining cells still lay out for live preview!
     * Encountering `\\` inside `{` does **not** emit a strict error at `\\`; instead the cell records `NodeFlags::UNCLOSED_BRACE_ACROSS_ROW`, so when `\end{array}` arrives, `\end{array}` emits `DiagOrigin::Strict` (`ErrorId::MissingBeginExtraEnd` at `\end{array}`'s `strict_offset`), matching MathJax identically while `DiagOrigin::Recovery` highlights the unclosed `{` in the editor!
2. **`ParsedFormula::first_strict_error()`**:
   Selects the unique `Notice` with `DiagOrigin::Strict { seq: 0, strict_offset }` and constructs `Error::parse(notice.message.clone(), strict_offset as usize)`. Recovery-only notices (`DiagOrigin::Recovery`) never participate in strict error selection.
3. **Pre-Error Side-Effect Isolation**:
   In `\def\foo{y} \undefinedcs \def\baz{x}`, emitting `seq == 0` on `\undefinedcs` freezes `env_at_first_error` (containing `\foo`, excluding `\baz`), freezes `strict_exported_labels`, and prevents equation-counter increment for that formula in `render_document*`.

### 4.2 Iterative $O(1)$-Machine-Stack `Drop`, `PartialEq` & Worklist Traversals

* **`SyntaxNode` and `SyntaxChunk` `Drop` & `PartialEq`**: Both implement explicit iterative destructors (unwrapping uniquely-owned `Arc` children onto a heap `Vec` worklist, matching `CstNode::drop` in `src/cst.rs:380-430`, `SemanticNode::drop`, and `Frame::drop`) and iterative `PartialEq` (fast-filtering by `(hash128, element, role, text_len)` and `Arc::ptr_eq`, then comparing child slices iteratively).
* **Mandatory 200,000-Level `2 MiB`-Stack Test**: `tests/stress.rs` constructs a 200,000-level deep `SyntaxNode` chain on a `2 MiB` stack thread and verifies zero stack overflow on `PartialEq`, `RedCursor` walk, LSP passes (`format`, `tokens`, `outline`, `expand`), and `Drop`.

---

## 5. Sublinear Incremental Engine, End-to-End Complexity & `Document` DAG

### 5.1 Persistent `TextRope` ($B = 32$) & Ping-Pong `RenderTape`

1. **Persistent `TextRope` (Reconciling Immutable Snapshots with Sublinear Prefix/Middle Edits)**:
   `TextRope` is an `Arc`-shared weight-balanced B-tree ($B = 16..32$) over `<= 1024`-byte UTF-8 leaf chunks, with each internal node storing `(byte_len: u32, utf16_len: u32, line_breaks: u32)`:
   * Retaining an immutable snapshot in `Snapshot` / undo history costs **$O(1)$ (`Arc::clone`)** with zero full-string copy.
   * Prefix, middle, and suffix edits copy at most one `<= 1 KiB` leaf + $O(\log N)$ internal nodes — completely eliminating `String::replace_range`'s $O(N)$ tail `memmove`.
   * LSP UTF-8 ↔ UTF-16 / UTF-32 `(line, character)` conversion runs in **$O(\log N)$ directly over `TextRope` summaries** without building or updating a separate `LineIndex` vector.
2. **Double-Buffered `RenderTape`**: `Session` swaps two reusable `RenderTape` buffers (`emit_tape_into`), eliminating per-keystroke `Vec<FlatCmd>` clones.

### 5.2 `BindingEnv`-Aware & `OPAQUE_LEX`-Safe Incremental Reparser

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
    // 1. O(log N) descent to innermost container strictly enclosing `del` that is NOT `OPAQUE_LEX`.
    //    Reads the container's saved entry `LexMode` (`Math`, `PlainText`, `RichText`, ...).
    let zipper = descend_outside_opaque_spans(prev_root, next_rope, del.clone(), ins_len);

    // 2. O(log N) B-tree split around `del`:
    //    - Expands `dirty_range` to fully cover any intersected or boundary-adjacent `OPAQUE_LEX`
    //      child (`\verb|...|`, `%...\n`, `\ce{...}`, plain `\text{...}`) from its trigger token!
    //    - Expands 1 leaf left/right if `ChunkSeamSummary` flags token coalescing (`\alp`+`ha`, `$$`),
    //      incomplete trailing slot recovery (`NodeFlags::RECOVERED_AT_END`, e.g. `\sqrt` + `{x}` -> `\sqrt{x}`),
    //      optional-bracket consumption, or right-side `NucleusModifier` attachment (`^`, `_`, `'`, `\limits`).
    let win = split_chunk_btree_opaque_safe(&zipper.container, next_rope, del, ins_len);

    // 3. Scan ONLY `next_rope.slice(win.next_bytes)` under `zipper.container.lex_mode` -> O(|Δ|)!
    let dirty_atoms = AtomScanner::scan_rope_slice(next_rope, win.next_bytes.clone(), zipper.lex_mode);

    // 4. Classify `dirty_atoms` against BOTH `env_in` (user macros, `\let`, `MacroShapeSummary`,
    //    `autoload` triggers) AND `&'static ELEMENT_INDEX`!
    //    Any macro with `MacroShapeSummary::MayAlterGroupOrBarrier`, any `ElementRole::GroupSplit`
    //    (`\over`), any `mutates_env` command, or any `autoload` trigger sets `DirtyFlags::IMPURE_SHAPE`.
    let algebra = evaluate_dirty_algebra(&dirty_atoms, env_in);

    match plan_recombination(&zipper.container, &win, &algebra) {
        // Regime 1 — Pure Balanced Window (`!IMPURE_SHAPE` & neutral Dyck & no crossed barrier):
        Recomb::BalancedWindow => { /* parse `dirty_atoms`, join B-trees in O(log N) */ }

        // Regime 2 — Right-Biased Unclosed-Opener Horizon (Suffix Live Typing Fix!):
        //   Requires `!IMPURE_SHAPE` (so no `\over` GroupSplit or barrier-expanding macro!),
        //   `algebra.dyck.closes.is_empty()`, `algebra.dyck.opens` non-empty, and `win.right.is_empty()`.
        //   Left chunks are provably closed and untouched -> 0 bytes of `win.left` re-lexed!
        Recomb::UnclosedTailHorizon => { /* parse tail horizon, join onto `win.left` in O(log N) */ }

        // Regime 3 — Row-Granular `BodyStructure::Grid` Slice (`!IMPURE_SHAPE`, neutral `{..}`/`\begin..\end`):
        Recomb::GridRowSlice => { /* split grid row B-tree, reparse affected row(s) in O(log M) */ }

        // Regime 4 — Impure Macro / `GroupSplit` `\over` / Crossed Scope Boundary:
        //   Ascend one container level (reusing lowered `SemanticItem` chunks via `ParseCache`).
        Recomb::AscendContainer => { /* pop 1 zipper frame and retry at parent container */ }
    }
}
```

### 5.3 Collision-Verified `ParseCache` & Exact `EnvEpoch` Witness

* **Structural Collision Verification**: Every `ParseCache` lookup keys on `(chunk.hash128, LexMode, ScopeStyle)` as a hash bucket and **always** verifies `Arc::ptr_eq(&entry.green, candidate) || entry.green == candidate` (iterative structural equality) before accepting a hit — eliminating silent 128-bit hash-collision aliasing.
* **Exact `(session_id, EnvEpoch)` + CoW `Arc::ptr_eq` Witness**:
  `ParseCache` lives exclusively inside `&mut Session` / `&mut Document` (never inside `Snapshot`, keeping `Snapshot: Send + Sync` with zero `Cell` / `RefCell`). Each `CachedChunk` stores `verified_session_id: u64` and `verified_epoch: u64` (mutated via `&mut ParseCache` on lookup):
  * If `(env.session_id, env.epoch) == (entry.verified_session_id, entry.verified_epoch)`, `BindingEnv` is **provably identical** in **$O(1)$ (two `u64` comparisons, zero collision risk)**.
  * Otherwise, `entry.read_set.matches_exact(env)` checks each `(NamespaceId, SymbolId)` probe via `Arc::ptr_eq` / exact payload equality on `DefRecord::payload` and updates `verified_epoch = env.epoch` on success.

### 5.4 Parse-Stage vs. End-to-End Keystroke Complexity

To be completely transparent about parse costs versus Stage-3 layout and flat FFI tape emission costs:

| Edit Scenario (`N` terms, `M` rows) | Parse + Stage-2 Lowering Cost | Stage-3 Layout (`compose`) Cost | Flat FFI `RenderTape` (`emit_tape` + `diff`) |
|---|---|---|---|
| **Prefix edit** (`x_0 + ` at byte `0`, `N = 2,000`) | **$O(\log N)$** (`TextRope` + B-tree + `EnvEpoch` $O(1)$) | **$O(\log N)$** with chunked `Row` `SubFrame` cache* ($O(N)$ when `max_width` Knuth-Plass active) | $O(N_{\text{cmds}})$ linear flat-array write (`~200k` ir @ 200 terms) |
| **Middle edit — braced** (`x_{500}` inside `{...}`) | **$O(\log N + |\text{scope}|)$** | **$O(\log N + |\text{scope}|)$** (`MemoSlot` + chunked `Row`*) | $O(N_{\text{cmds}})$ linear flat-array write |
| **Middle edit — flat sum** (`a_500` in `a_1 + ... + a_2000`) | **$O(\log N + B)$** ($B \le 32$ leaf chunk) | **$O(\log N + B)$** via seam-only (**INV-4**) chunked `Row` `SubFrame`s* | $O(N_{\text{cmds}})$ linear flat-array write |
| **Suffix edit — unclosed typing** (`\frac{\sqrt{x + ` at tail) | **$O(\log N + |\text{tail}|)$** (`0` left bytes re-lexed) | **$O(\log N + |\text{tail}|)$*** | $O(N_{\text{cmds}})$ linear flat-array write |
| **Grid row/cell edit** (row 25 of $50 \times 4$ `align`) | **$O(\log M + |\text{row}|)$** | **$O(M \cdot C)$** Tier-2 column solver; **`1` cell** Tier-1 composed (`199` reused) | $O(N_{\text{cmds}})$ linear flat-array write |
| **Document edit** (formula #12 of 300 in `Document`) | **$O(\log n_{12})$** (`1` formula parsed; `299` untouched) | **`1` formula** composed when $\Delta_{\text{eq}} = 0$ and labels unchanged | **`1` formula** tape emitted (`299` tapes untouched) |

*\*Stage-3 Companion (`ChunkedRow` `SubFrame` Caching)*: Because `Frame` is already hierarchical and origin-relative ([docs/ir.md §4](ir.md#4-hierarchical-frame-tree--irelement)) and `ComposedBox` spacing is strictly seam-local (**INV-4**: depends only on `(left.last_class, right.first_class)`), grouping unmodified B-tree `SyntaxChunk` slices of >32 top-level `Row` items into cached `ComposedChunk { frame: Arc<Frame>, first_class, last_class }` nodes reduces unbraced top-level `Row` composition (when `max_width: None`) from $O(N)$ to $O(\log N)$, leaving only the contiguous `#[repr(C)]` FFI `RenderTape` flatten pass linear in drawn primitives.

### 5.5 Multi-Formula `Document` Incremental Propagation DAG (Including Equation Counters)

Each `FormulaSlot` in `Document` tracks **three independent cross-formula dependency channels** (using `env_at_first_error` in strict document mode and `env_after_recovered` in live editor mode):

1. **`BindingEnv` Channel (`env_out`)**: If `slot[k].env_out` changes (`!BindingEnv::ptr_eq`), downstream formula `j > k` re-lowers **only** if `slot[j].union_read_set` intersects the changed `(NamespaceId, SymbolId)`s or `slot[j]` reads a newly activated package.
2. **Equation Counter Channel (`eq_counter_in -> eq_counter_out`, `consumes_eq_counter: bool`)**: Tracked **independently of symbol reads**! If an edit adds or removes a numbered equation in `slot[k]` ($\Delta_{\text{eq}} = \text{new\_out} - \text{old\_out} \ne 0$), every downstream `slot[j]` (`j > k`) receives `eq_counter_in += Δ_eq`, and every `slot[j]` with `consumes_eq_counter == true` **re-runs Stage-3 `equations::display` layout** (reusing 100% of its `ParsedFormula` without re-parsing!). Any `\label` defined inside a renumbered `slot[j]` automatically inserts its `SymbolId` into `changed_labels`.
3. **Label Cross-Reference Channel (`exported_labels` ↔ `referenced_labels`)**: Any formula `m` (backward *or* forward, `m < k` or `m > k`) whose `referenced_labels` intersects `changed_labels` re-runs Stage-3 layout with the updated label map (zero re-parsing).

---

## 6. Generic Zero-I/O LSP Layer (`src/lsp/`) & `crates/formula-lsp`

`src/lsp/` implements all 16 LSP 3.17 capabilities as pure methods on `Session` and `Document` without command-name `match` statements:

* **Diagnostics (`notices`, `revision`)**: Streams all `DiagOrigin::Strict` and `DiagOrigin::Recovery` notices with `RelatedSpan`s and `Fix`es. Pull diagnostics (`textDocument/diagnostic`) return an exact, collision-free monotonic `resultId = format!("v{}:{}", doc.version, doc.revision())`.
* **Completion & Call Help (`complete`, `help`)**: `RedCursor` locates `(SyntaxNode, active SlotSpec)` in $O(\log N)$:
  * `SlotSyntax::BracedIdent(ns)` completes all visible `DefRecord`s in `ns` (e.g. `NamespaceId::LABEL` with rendered `(3)` tag preview; `NamespaceId::ENVIRONMENT` ranking the innermost open `\begin{name}` #1 inside `\end{|}`) + static `ELEMENT_INDEX` entries.
  * `SlotSyntax::KeyVal(schema)` completes typed keys/values from `schema`.
  * General cursor positions complete visible `BindingEnv` macros + active/autoload `ElementSpec`s valid in `cursor.lex_mode()`, synthesizing snippet tabstops (`\frac{$1}{$2}`) from `ElementSpec::slots` and attaching `\require{pkg}` `additionalTextEdits` for unloaded non-autoload packages.
* **Hover with Expansion Trace & Instant Subtree SVG (`hover`)**: Renders `ElementSpec::doc` (package, signature, Unicode scalar, `SemAtomClass`), `DefRecord` + 1-step/full `ExpansionRecord` trace, optional `element.lsp.on_hover`, and an **inline `data:image/svg+xml` preview** by looking up the hovered `SyntaxNode` in `NodeSemanticIndex` and calling `compose_root` + `crate::svg::to_svg` on that cached `Arc<SemanticNode>`!
* **Lexical Navigation & Safe Rename (`definition`, `references`, `rename`, `occurrences`, `paired`)**: Driven generically by `SymbolTable` (`DefId` ↔ `RefId` across all 7 `NamespaceId`s, respecting `{...}` and `\begingroup..\endgroup` shadowing vs. `\global`/`\gdef`, rejecting rename on built-in primitives, and checking for lexical capture collisions) + `element.lsp.on_linked_ranges` for simultaneous `\begin{env}` ↔ `\end{env}` editing.
* **Chunk-Delta Semantic Tokens, Outline, Actions, Formatter, Folds, Swatches & Hints (`tokens`, `tokens_delta`, `outline`, `actions`, `format`, `folds`, `expand`, `swatches`, `hints`)**: All iterative worklist passes over `SyntaxChunk` / `SyntaxNode` (`O(1)` machine stack, WASM-safe), diffing unchanged `SyntaxChunk` pointers (`Arc::ptr_eq`) for $O(\log N + |\Delta|)$ `tokens_delta`.

---

## 7. Static Guardrails, Non-Breaking Migration Roadmap & Exact Verification Gates

### 7.1 Compile-Time & Automated CI Guardrails (`tests/architecture_audit.rs`)

1. **Zero-Leak Compile-Time Boundary**: `Host` fields and `parse::core::*` modules are `pub(in crate::parse::core)`; `parse::core` and `src/lsp/` cannot import `parse::elements::*`.
2. **Automated Source Audit (`tests/architecture_audit.rs`)**:
   * Asserts zero `unsafe`, zero mutable `static` / `OnceLock` / `LazyLock` / `thread_local!`, zero `reconstruct_text`, and zero `is_strict` under `src/parse/elements/`.
   * Asserts zero hardcoded TeX command branches (`"\\frac"`, `"\\verb"`, `"\\over"`, `"\\ce"`, `"align"`, `"array"`) under `src/parse/core/` and `src/lsp/`.
   * Extends `zero_g_j_y_public_identifier_audit` (`tests/incremental.rs:470`) to `document.rs` and `lsp/mod.rs` + all FFI/UniFFI/WASM exports.
   * Exercises every `ElementSpec` in `ELEMENT_INDEX` against truncated prefixes to verify panic-free `FullSink` recovery and valid `SlotSpec` snippet/help metadata.

### 7.2 Five-Phase Non-Breaking Migration Roadmap (`main` Always Green)

Because `src/semantic/` directly depends on `src/cst.rs`, `src/parse/` is built and differential-tested **in parallel** during Phases 1–2 so `main` compiles and passes 100% of CI checks at every merge, followed by an **atomic cutover and legacy deletion** in Phase 3:

| Phase | Deliverables & Switch Point | CI Gate on Merge (`main` stays 100% operational) |
|---|---|---|
| **Phase 1: Parallel `parse::core` Kernel** | Land `src/parse/{element, host, tree, symbol, notice}.rs` and `src/parse/core/{rope, lexer, cursor, dyck, incremental, env, cache, sink, driver}.rs` alongside existing `cst.rs` + `semantic/`. | Unit tests + 200,000-level `2 MiB`-stack iterative `Drop`/`Eq` tests; existing public APIs untouched (`0%` Callgrind delta). |
| **Phase 2: Core TeX & `amsmath` Elements + Differential Harness** | Land `groups`, `modifiers`, `fractions`, `radicals_accents`, `symbols_switches`, `boxes`, `text` (`\verb`), `defs`, `refs_tags`, and `grids` under `src/parse/elements/`. | Differential test asserts `BatchSink == FullSink.strict_projection() == main` across base + `ams` records of `suite.tsv` and `layout/formulas.tsv`. |
| **Phase 3: Extension Elements, Atomic Cutover & Legacy Deletion** | Land `mathtools`, `physics`, `mhchem` (`ProvenanceBuf` splice), `bussproofs`, `amscd`, `pkg_control`, and `Document`. **Atomically switch** `render_latex*`, `render_document*`, `render_latex_segments`, `compile_math`, and `Session` to `src/parse/`, **and delete `src/cst.rs` (2,702 lines) and `src/semantic/` (45,250 lines) in the same PR**. | Full `suite.tsv`, `layout/formulas.tsv`, `mhchem/cases.tsv`, `100` SVG snapshots, all 5 platform SDKs, and Callgrind `--callgrind-limits='ir=1%'` vs. `main`. |
| **Phase 4: Generic `src/lsp/` Methods & Host Bindings** | Expose `complete`, `help`, `hover` (+ inline SVG), `definition`, `references`, `rename`, `tokens*`, `outline`, `actions`, `format`, `folds`, `expand`, `occurrences`, `paired`, `swatches`, `hints` on `Session` & `Document` across Rust, C ABI, UniFFI, C#, and WASM. | Binding smoke tests (`tests/c/smoke.c`, Swift, Kotlin, .NET, Playwright Web editor) + `zero_g_j_y_public_identifier_audit`. |
| **Phase 5: `crates/formula-lsp` Binary & Keystroke Fuzz Target** | Ship `crates/formula-lsp` stdio server binary and `fuzz/fuzz_targets/parse_incremental_lsp.rs` fuzzing arbitrary local edits + all 16 LSP queries at every keystroke. | `cargo-fuzz` corpus seed sweep (including `\let`/`\def` delimiter/barrier aliases, `autoload`, `\verb`, `\ce`, and nested grids). |

### 7.3 Exact Repository Acceptance & Governance Gates

1. **MathJax 4.1.3 Testsuite Parity & Departures Governance**:
   * On all **`2,910` of `2,949` inputs** in `crates/formula-core/testdata/mathjax-suite/suite.tsv`, `BatchSink` and `FullSink::first_strict_error()` match MathJax 4.1.3 identically except for the **`45` recorded departures** in `crates/formula-core/testdata/mathjax-suite/differences.tsv`.
   * **Departures Rule**: `differences.tsv` may only stay unchanged or shrink; any intentional new behavioral departure from MathJax 4.1.3 must be justified by primary TeX / LaTeX sources (*The TeXbook*, `tex.web`, `.dtx` / `.sty`) and recorded in `docs/mathjax-architecture.md` §Departures in the same PR.
2. **XeTeX Layout, `mhchem` & Gallery Snapshot Parity**:
   * All **`189` formulas** in `crates/formula-core/testdata/layout/formulas.tsv` match XeTeX except the recorded entries in `testdata/layout/differences.tsv`.
   * All **`3,073` cases** in `crates/formula-core/testdata/mhchem/cases.tsv` (and `165,144` generated `scripts/mhchem/cases.mjs` inputs) and all **`100` SVG snapshots** in `crates/formula-core/tests/snapshots/` pass unchanged.
3. **Callgrind (`gungraun`) Cold-Batch & Incremental Instruction Gates (`benches/render.rs`)**:
   * Cold batch benchmarks (`setup::*`, `common::*`, `long::*`, `mhchem::*`, `document::*`, `output::*`, `svg::*`) pass `--callgrind-limits='ir=1%'` against `main` (`BatchSink` zero-LSP-overhead verification).
   * Incremental benchmarks verify sublinear instruction scaling at size $N$ vs. $4N$ across prefix, flat-middle, unclosed-tail (`\frac{\sqrt{x + `), grid-row (`50 × 4` `align`), and 300-formula `Document` edits.
4. **50,000-Step Differential Equivalence Fuzz Gate**:
   * Across randomized prefix, middle, suffix, undo/redo, macro/let-delimiter alias (`\newcommand{\lp}{\left(}`, `\let\lb=\left`, `\def\a{\over}`, `\newcommand\amp{&}`, `\def\b{\begin{array}{c}}`), `autoload`, `\verb`, and unclosed-delimiter traces, incremental `Session` / `Document` outputs match cold compilation bit-for-bit on `RenderTape` (`FCTP`), `Notice`s, `SymbolTable`, and `TokenSpan`s.

---

## 8. Open Review Decisions

1. **`crates/formula-lsp` Wire Types**: Implement lean internal LSP 3.17 JSON-RPC request/response structs using existing workspace `serde` + `serde_json` (zero new dependencies in `Cargo.lock`), or add `lsp-types` as a standalone dependency restricted strictly to `crates/formula-lsp` (never `formula-core`)?
2. **Stage-3 `ChunkedRow` `SubFrame` Threshold**: Enable automatic Stage-3 `ChunkedRow` `SubFrame` caching (§5.4) for all unbraced `Row` sequences with `> 32` items when `max_width.is_none()`, or gate behind `Session` / `Document` live-editing mode so batch `Frame` trees keep identical flat `Row` depth?
