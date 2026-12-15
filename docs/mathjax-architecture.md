# TeX Input & Unified Three-Stage Architecture

`formula-core` combines complete MathJax 4.1.3 / `amsmath` / TeX feature parity with a **single, unified three-stage compilation pipeline** (`CST` → `Semantic IR` → **Composition IR** `Frame` / `Snapshot` / `RenderTape`, `IR_VERSION = 1`). Both batch rendering (`render_latex`, `render_latex_recover`, `render_document`, `render_document_recover`, `render_latex_segments`) and stateful incremental live editing (`Session`, `compile_math`, `compile_with_font`) execute the exact same pipeline. Nothing of MathML is carried over: there are no intermediate MathML DOM nodes, no MathML serialization, and no MathML post-filter passes.

Features follow MathJax 4.1.3 (`ts/input/tex`) and `amsmath`: `formula-core` implements MathJax's modular packages, `amsmath`'s user commands and environments that MathJax lacks (see [Features from amsmath](#features-from-amsmath)), and `bussproofs.sty`'s `\doubleLine` and `\dottedLine` in its `bussproofs` package. Behavior follows TeX and LaTeX's sources; every deliberate departure from MathJax is recorded with its authoritative TeX/LaTeX source under [Departures from MathJax](#departures-from-mathjax).

---

## Unified Three-Stage Pipeline (`INV-1` – `INV-6`)

Batch compilation (`src/render.rs`) and stateful live editing (`Session` in `src/session.rs`) share three strictly decoupled, `Arc`-shared, deterministic stages:

```text
UTF-8 TeX Source (+ Incremental Edit in Session)
   │
   ▼  Stage 1: src/cst.rs  (INV-1, INV-2)
Position-Independent Lossless CST  (Arc<CstNode>, Hasher128, Typed-Dyck ScopeBalance)
   │
   ▼  Stage 2: src/semantic/  (INV-3)
Scoped Macro & Package Lowering    (pkg_catalog.rs, packages.rs, CoW MacroEnv, MacroReadSet Firewall)
Origin-Independent Semantic IR     (128-bit hash-consed Arc<SemanticNode>: lower, commands, env_grid, extra_pkgs, font_pkgs)
   │
   ▼  Stage 3: src/compose/, src/ir.rs, src/tape.rs, src/equations.rs, src/linebreak.rs  (INV-4, INV-5, INV-6)
Composition IR (`IR_VERSION = 1`)  (Arc<Frame> ──► Snapshot ──► RenderTape [FCTP] & ShapeOutlines [FCGO])
```

### Stage 1: Position-Independent Lossless CST (`src/cst.rs`)

* **Lossless UTF-8 Tokenization**: `lex_tokens` partitions UTF-8 TeX input into `CstToken`s (`ControlWord`, `ControlChar`, `OpenBrace`, `CloseBrace`, `OpenBracket`, `CloseBracket`, `SuperMark`, `SubMark`, `CellSep`, `HashMark`, `TildeSpace`, `DollarMark`, `PrimeMark`, `Whitespace`, `Comment`, `VerbSpan`, `CharTok`) whose inline `CompactText` stores tokens up to 22 bytes with zero heap allocation, reconstructing the exact input byte-for-byte (`CstNode::reconstruct_text`).
* **INV-1 (Zero Absolute Offsets)**: `CstNode` stores *only* `kind: NodeKind` (`Root`, `BraceScope`, `CmdScope`, `EnvScope`, `EnvRow`, `EnvCell`, `MalformedScope`), `text_len: u32`, a collision-resistant 128-bit multiplicative hash `hash128: u128` (`Hasher128`), and `children: Arc<[CstElement]>`. Neither `CstNode` nor `CstToken` stores absolute byte offsets, line/column numbers, or parent pointers, so edits earlier in the buffer never invalidate downstream subtrees.
* **INV-2 (Typed-Dyck Incremental Scope Reparser)**: On `Session::edit`, `reparse_cst` expands the dirty region outward *only* to the innermost enclosing balanced lexical scope (`{...}`, `\begingroup...\endgroup`, `\begin{name}...\end{name}`, or `Root`), verified algebraically via an associative non-commutative typed-Dyck syntactic monoid (`ScopeBalance::Reduced { closes, opens }` vs. absorbing `ScopeBalance::Crossed` for crossed delimiters such as `{ \begin{matrix} } \end{matrix}`). Unmodified sibling and exterior `CstNode`s are reused via `Arc::clone` (`cst_reused`).

### Stage 2: Modular Package Engine, Scoped Macro Expansion & Semantic IR (`src/semantic/`)

* **Modular Package & Option Engine (`pkg_catalog.rs`, `packages.rs`)**: `RenderEngine` configures active MathJax 4.1.3 / `amsmath` packages (`base`, `ams`, `newcommand`, `textmacros`, `require`, `autoload`, `configmacros`, `color`, `colortbl`, `cancel`, `enclose`, `bbox`, `boldsymbol`, `centernot`, `upgreek`, `gensymb`, `extpfeil`, `mathtools`, `braket`, plus on-demand packages `physics`, `mhchem`, `bussproofs`, `amscd`, `cases`, `empheq`, `colorv2`, `bbm`, `bboldx`, `dsfont`, `mathrsfs`, `textcomp`, `units`, `unicode`, `verb`, `fontsizev3`, `setoptions`, `tagformat`, `noerrors`, `noundefined`, `html`, `action`, `texhtml`), enforcing package priorities, dependencies, option validation, `\require`, and `autoload`.
* **Origin-Independent `SemanticNode` (`lower.rs`, `commands.rs`, `env_grid.rs`, `extra_pkgs.rs`, `font_pkgs.rs`)**: CST subtrees lower into 128-bit hash-consed `Arc<SemanticNode>`s (`SemanticKind`: `Row`, `Sym`, `OpAtom`, `Scripts`, `SideSet`, `Frac`, `Radical`, `DelimGroup`, `FixedDelim`, `Accent`, `BarLine`, `HorizBrace`, `Stack`, `ExtArrow`, `StyleChange`, `Boxed`, `Phantom`, `HalfPhantom`, `Smash`, `Lap`, `Shift`, `Kern`, `Rule`, `XMathStrut`, `VBox`, `LineBreak`, `WordSpace`, `Strike`, `Enclose`, `ClassOverride`, `MathChoice`, `CenterOver`, `Table`, `Penalty`, `Discretionary`, `IndentAlign`, `Ref`, `DotsFor`, `DisplayDelimiter`, `ProofTree`, `Inference`, `Sequent`, `Placeholder`, `Malformed`) with parent-relative UTF-8 spans (`SemanticItem { rel_src_start, src_len, node }`).
* **INV-3 (`MacroEnv` & `MacroReadSet` Dependency Firewall)**: User macros (`\def`, `\newcommand`, `\renewcommand`, `\let`, `\DeclareMathOperator`, `\DeclarePairedDelimiter`), user environments (`\newenvironment`), custom column types (`\newcolumntype`), tag forms (`\newtagform`, `\usetagform`), and custom colors (`\definecolor`) live in a persistent Copy-on-Write `MacroEnv`, while global assignments (`\gdef`, `\xdef`, `\global\def`, `\begingroup` / `\endgroup` escapes) propagate outward via `MacroDelta`. During lowering, `MacroReadSet` records **both positive (`Some(def_hash128)`) and negative (`None`)** probes across `ProbeSpace::{Macro, Env, Color}`.
* **Style-Orthogonal Caching**: `SemanticCache` keys on `(cst_hash128, ScopeMode { in_text, font, bold_mode })` guarded by `MacroReadSet::matches_env` and cumulative `LowerBudget` limits. Because `PaintToken` and `MathLevel` are excluded from `ScopeMode`, editing `\color{red}{...}` to `\color{blue}{...}` or toggling `\displaystyle` reuses cached `SemanticNode` subtrees with `ir_rebuilt == 0`.
* **Strict vs. Fault-Tolerant Diagnostics**: Batch rendering (`RenderEngine::compile_strict`) reports exact MathJax error IDs, messages, and UTF-8 offsets (`StrictParseError` -> `Error`), with optional `noerrors` source-box recovery; incremental `Session` editing isolates incomplete or malformed constructs locally as `SemanticKind::Malformed` + `ParseIssue`, rendering an inline `FrameRole::ErrorBox` without poisoning sibling scopes.

### Stage 3: Fixed-Point `Frame` Composer, Numbering, Line Breaking & `RenderTape` (`src/compose/`, `src/equations.rs`, `src/linebreak.rs`, `src/ir.rs`, `src/tape.rs`)

* **Deterministic `Q16.16` TeX Appendix G Layout**: `compose_root` lays out `SemanticNode`s using OpenType `MATH` metrics (`NewCMMath`) in `Q16.16` fixed-point `EmUnit`s (`ONE_EM = 65_536`, `u` rightward, `v` upward from baseline), producing origin-relative (`(0, 0)`), span-relative `Arc<Frame>` containers ([ir.md](file:///home/antigravity/nouprax/formula-core/docs/ir.md)).
* **INV-4 (Seam-Only Sequence Assembly)**: Each `ComposedBox` records boundary spacing metadata (`first_class`, `last_class` in `SemAtomClass`, `italic_corr`, `accent_attach`, `is_one_char`, `slant_in_advance`), allowing horizontal `Row` assembly to compute inter-atom TeX spacing strictly at adjacent seams without inspecting interior children.
* **INV-5 (`MemoSlot` Frame Cache with Structural Collision Verification)**: `ComposeCache` memoizes laid-out `ComposedBox`es by `MemoSlot { ir_hash128, level: MathLevel, cramped, scale: EmUnit, ink: PaintToken }` (`frame_hits` / `frame_misses`), verifying hits via `Arc::ptr_eq` backed by iterative structural equality on `SemanticNode` so hash collisions can never alias distinct subtrees.
* **INV-6 (Two-Tier `amsmath` Grid Decoupling)**: Matrix and alignment environments (`matrix`, `pmatrix`, `cases`, `array`, `align`, `gather`, ...) decouple cell composition from grid alignment. Tier 1 memoizes each cell independently by `(MemoSlot, cell_mode)` (`cells_reused` / `cells_computed`, also collision-verified against `SemanticNode`), so editing one cell in an $M \times N$ matrix recomposes only that cell before Tier 2 solves column widths, alignment pairs, rules, and row baselines.
* **Equation Numbering & Knuth-Plass Line Breaking (`src/equations.rs`, `src/linebreak.rs`)**: Display equation numbering (`\tag`, `\tag*`, `\notag`, `\raisetag`, `\label`, backward/forward `\ref` & `\eqref` across `render_document`) and TeXbook Ch. 14 inline segments (`render_latex_segments`) / Ch. 19 ragged-right display line breaking (`Overflow::Linebreak` / `Overflow::Scale`) operate directly on `SemanticNode` and `Frame` / `Snapshot`.
* **Snapshot, Binary Wire Tapes & Spatial Queries**: `Snapshot` wraps the root `Arc<Frame>` to emit flat `#[repr(C)]` `RenderTape`s (`FCTP`) and deduplicated `ShapeOutlines` (`FCGO`) (`IR_VERSION = 1`), compute incremental `TapeDiff`s, and answer `hit_test`, `caret_rect`, and `selection_rects` queries directly over the `Frame` hierarchy. Every `Session` step reports exact `StepStats` (`cst_rebuilt`, `cst_reused`, `ir_rebuilt`, `ir_reused`, `frame_hits`, `frame_misses`, `cells_computed`, `cells_reused`), verified by differential tests against cold `compile_math`.

---

## Goal (the bar a pull request must meet)

1. **Unified Pipeline.** Batch rendering (`render_latex`, `render_document`, `render_latex_segments`) and incremental live editing (`Session`, `compile_math`) run through the single three-stage pipeline (`cst` → `semantic` → `compose` / `ir` / `tape`). Every TeX, MathJax 4.1.3, and `amsmath` capability maps cleanly onto this architecture (see [Architecture & Package Mapping](#architecture--package-mapping)).
2. **Packages.** Each MathJax package is modular in `src/semantic/pkg_catalog.rs` and `src/semantic/packages.rs`, preserving MathJax's package names, commands, environments, options, priorities, and dependencies (`\require`, `autoload`, `configmacros`, and `setoptions` included).
3. **Behavior.** Checked directly without MathML:
   - On the inputs of MathJax's TeX testsuite (`testsuite/tests/input/tex`, 2949 inputs), `formula-core` accepts what MathJax accepts and rejects what it rejects, with MathJax's error messages, differing only on recorded departures.
   - Incremental `Session::edit` sequences produce `Snapshot`s and `RenderTape`s bit-identical to cold `compile_math`.
4. **Spans.** Every `CstNode`, `SemanticItem`, `ChildItem`, and `FlatCmd` carries exact UTF-8 source spans (`rel_src_start`, `src_len` -> root `src_start..src_end`) for interactive hit-testing, carets, selections, and diagnostics.
5. **Departures.** Every difference from MathJax is recorded below, with the TeX or LaTeX source that justifies it.

## Design Principles & Rust Adaptations

These architectural choices achieve deterministic native/WASM execution and sub-millisecond incrementality while preserving TeX and MathJax mathematical semantics:

- **Instance-owned registries and environments (zero process-global `OnceLock` / `LazyLock`).**
  Package catalogs are pure `const` tables (`pkg_catalog.rs`), while configured package state, option policies, user macros, environments, column types, tag forms, and custom colors live in per-instance `RenderEngine` (`packages.rs`) and Copy-on-Write `MacroEnv` (`semantic/mod.rs`). Likewise, `Session` (`session.rs`) owns its incremental caches (`CstNode`, `SemanticCache`, `ComposeCache`) with zero process-global mutable singletons.
- **Immutable `Arc` DAGs (zero parent pointers or reference cycles).**
  CST (`Arc<CstNode>`), Semantic IR (`Arc<SemanticNode>`), and Composition IR (`Arc<Frame>`) trees are immutable, hash-consed DAGs with parent-relative spans and coordinates, eliminating parent-pointer mutation and `Rc` cycles (verified in `semantic::packages::suite_tests`).
- **Source spans survive macro expansion.**
  Each parsed token or expanded macro token slice preserves the UTF-8 byte span of the user input it came from (macro arguments keep their own byte spans; synthesized replacement tokens map to the macro invocation span), feeding `SemanticItem { rel_src_start, src_len }`, `ChildItem { rel_src_start, src_len }`, and `FlatCmd { src_start, src_end }`.
- **Linear token-slice macro expansion.**
  Instead of concatenating `text + parser.string.slice(parser.i)` on every macro call (which is quadratic on chained macros or `\ce`), Stage 2 expands `Arc<[CstToken]>` token streams in time proportional to the expansion itself while enforcing formula-wide `maxMacros`, `maxBuffer`, and `LowerBudget` limits without copying unparsed tails.
- **Equation numbers and cross-references are assigned at layout.**
  Stage 2 records equation numbering metadata (`EquationEnvSpec`, `RowTagSpec`, `TaggingSpec`) and `\ref` / `\eqref` nodes (`SemanticKind::Ref`), while `equations.rs` resolves automatic numbers, tag forms, and backward/forward cross-references during layout into `EqMark` and `LinkArea` annotations, keeping lowered trees independent of document position.
- **Unified `TableSpec` grid model.**
  Array and alignment extensions—including `colortbl`'s `\cellcolor`, `\rowcolor`, and `\columncolor`, `array.sty`'s `>{...}` / `<{...}` templates and `p`/`m`/`b`/`w`/`W` columns, `empheq`'s display-height side delimiters, `cases`'s `numcases` / `subnumcases`, and `amsmath`'s `\intertext` / `\hdotsfor`—lower directly into strongly typed fields on `TableSpec` (`semantic/env_grid.rs`).
- **Unified text-mode and inline-math scopes.**
  `\text`, `\mbox`, `\hbox`, `\parbox`, `textmacros`, and `textcomp` lower text runs and embedded `$...$` / `\(...\)` inline math through `ScopeMode { in_text, font, bold_mode }` and `FrameRole::TextRun` / `VBox` containers, creating nested scopes on font, size, or color switches.
- **Structured proof trees (`bussproofs`).**
  Instead of mutating suspended parser stacks or adjusting MathML tables after DOM measurement, `semantic/extra_pkgs.rs` lowers `\AxiomC`, `\Axiom$...\fCenter...$`, `\UnaryInfC`..`\QuinaryInfC`, `\doubleLine`, `\dottedLine`, and `\DisplayProof` into `SemanticKind::{ProofTree, Inference, Sequent}`, which Stage 3 composes directly per `bussproofs.sty`.
- **`mhchemParser` is translated natively.**
  MathJax's `mhchem` package delegates `\ce` and `\pu` to `mhchemParser` 4.2.1. Its patterns, state machines, and actions live in `mhchem/parser.rs`, `mhchem/machines.rs`, and `mhchem/texify.rs`, with transition tables compiled ahead of time in `mhchem/machines_data.rs`.
- **Regular expressions are compiled at build time.**
  Every JavaScript regular expression used by option, unit, color, and `mhchemParser` parsing (`re!(source, flags)`) is compiled ahead of time into `regexp/data.rs` with exact JS semantics (lookaheads, lazy quantifiers, backreferences, `i` folding) and linear character-class skip optimizations, verified against `crates/formula-core/testdata/regexp/mathjax.tsv`.
- **Errors are values and recoverable boxes.**
  `StrictParseError` and `Error` carry MathJax's exact formatted message and UTF-8 byte offset. With `noerrors` in `render_latex_recover` / `render_document_recover`, whole-formula errors format as source boxes (`ThemeSlot::ErrorStroke` on `ThemeSlot::ErrorSurface`); in incremental `Session` editing, malformed scopes recover locally as `FrameRole::ErrorBox` + `ParseIssue`.
- **Deep nesting never overflows native or WASM stacks.**
  Deep recursive lowering, `mhchem` evaluation, and layout execute as arena-allocated async frames on an explicit heap-backed stack (`stack::Calls` / `stack::run` in `src/stack.rs`) alongside iterative worklists, avoiding WebAssembly's fixed call-stack ceiling. Likewise, `CstNode`, `SemanticNode`, and `Frame` implement explicit iterative `O(1)`-stack `Drop` destructors (and iterative `PartialEq` on `SemanticNode`) so comparing or dropping trees nested thousands of levels deep uses `O(1)` call-stack space while the 800-level nesting bound caps total time and memory.

## Work in step with the formula

Parsing, semantic lowering, and fixed-point composition scale linearly
with formula length and drawn primitives (`crates/formula-core/tests/complexity.rs`
verifies heap allocations at size $N$ vs. $4N$):

- **Hierarchical `SubFrame` sharing (`O(1)` container nesting).** Placing
  a laid-out `Arc<Frame>` inside an enclosing `Frame` wraps it in a single
  `ChildItem` with parent-relative `(du, dv)` and `PaintToken::Inherit`,
  never copying interior items per nesting level. `Snapshot::emit_tape`
  translates coordinates and resolves inherited ink in a single linear
  pass into `RenderTape`.
- **Sub-linear incremental edits.** In `Session::edit`, unmodified lexical
  scopes (`Arc<CstNode>`), semantic subtrees (`Arc<SemanticNode>`), frames
  (`Arc<Frame>`), and matrix `TableCell`s are reused without recomputation.

What grows super-linearly does so only where TeX's own semantics require it:

- **Nested macro arguments are scanned per level** (bounded by the
  800-level nesting limit).
- **Extensible assemblies** (nested tall radicals, wide braces, extensible
  arrows) emit glyph pieces proportional to geometric span.
- **Exponential macro definitions** (`\def\a{\b\b}`) are halted
  deterministically by `maxMacros` (`1000`), `maxBuffer` (`5 KiB`),
  `LowerBudget`, and `\ce`'s expansion budget (`256×` input length).

## Architecture & Package Mapping

### Unified Pipeline & Core Modules (`crates/formula-core/src/`)

| Stage / Subsystem | Rust Module(s) | Key Types & Responsibilities |
| --- | --- | --- |
| Stage 1: Lossless CST | `cst.rs` | `CstToken`, `CstNode`, `Edit`, `Hasher128`, `ScopeBalance` (typed-Dyck monoid), `lex_tokens`, `parse_cst`, `reparse_cst` (**INV-1**, **INV-2**) |
| Stage 2: Semantic IR & `MacroEnv` | `semantic/mod.rs`, `semantic/lower.rs` | `SemanticNode`, `SemanticKind`, `SemanticItem`, `MacroEnv`, `MacroDelta`, `MacroReadSet` (positive & negative probes), `ScopeMode`, `SemanticCache`, `LowerBudget`, `lower_cst` (**INV-3**) |
| Stage 2: Commands & Macros | `semantic/commands.rs`, `semantic/font_pkgs.rs` | Built-in TeX / MathJax / `amsmath` / `mathtools` commands, `\def` / `\newcommand` / `\let` / `\DeclareMathOperator` / `\DeclarePairedDelimiter`, math alphabet & font-package mappings, script attachment, `PaintToken` resolution |
| Stage 2: Grids & Environments | `semantic/env_grid.rs` | `TableSpec` lowering for `amsmath` (`matrix`, `align`, `gather`, `multline`, `cases`, `split`), LaTeX `array` (`>{...}`, `<{...}`, `p`/`m`/`b`/`w`/`W`), `colortbl`, `empheq`, `numcases` / `subnumcases`, `\newcolumntype`, `\newenvironment` (**INV-6**) |
| Stage 2: Specialized Packages | `semantic/extra_pkgs.rs` | `physics` (`xparse` argument specs, `\qty`, `\dv`, `\pdv`, `\mqty`, ...), `bussproofs` (`prooftree`, `\Axiom`, `\fCenter`, `\doubleLine`, `\dottedLine`), `amscd` (`CD`), `empheq` delimiters, `textcomp`, `\mmlToken`, `indentalign`, `\penalty` |
| Stage 2: Package Catalog & Engine | `semantic/pkg_catalog.rs`, `semantic/packages.rs`, `options.rs` | Modular MathJax 4.1.3 package registry, option schemas, priorities & dependencies, `RenderEngine` (`\require`, `autoload`, `configmacros`, `setoptions`, `tagformat`, `noerrors`, `noundefined`), `LoweredFormula` |
| Stage 3: Fixed-Point Composer | `compose/mod.rs`, `compose/metrics.rs`, `compose/rules.rs` | `ComposedBox`, `MemoSlot`, `ComposeCache` (collision-verified `Frame` + Tier-1 `TableCell` caches), OpenType `MATH` Appendix G layout, `compose_root` (**INV-4**, **INV-5**, **INV-6**) |
| Stage 3: Numbering & Line Breaking | `equations.rs`, `linebreak.rs` | `TagMode`, `TagSide`, `\tag` / `\label` / `\ref` / `\eqref` assignment, TeX `\eqno` / `\leqno` & `amsmath` display layout, TeXbook Ch. 14 inline `Segment`s & Ch. 19 ragged-right display line breaking (`Overflow`) |
| Chemistry (`mhchem`) | `mhchem/mod.rs`, `mhchem/parser.rs`, `mhchem/machines.rs`, `mhchem/machines_data.rs`, `mhchem/texify.rs` | Ahead-of-time `mhchemParser` 4.2.1 state machines for `\ce`, `\cf`, `\pu`, `\bond`, `\ca`, `\mhchemtextchoice`, and extensible reaction arrows |
| Build-Time JS RegExp | `regexp/mod.rs`, `regexp/sources.rs`, `regexp/data.rs`, `regexp/tree.rs` | Compile-time JS-semantics regular expressions (`re!(source, flags)`) with character-class skip tables |
| Units, Colors, Enclosures & Shapes | `unit_util.rs`, `color.rs`, `color_table.rs`, `enclose_util.rs`, `shapes.rs` | 13 TeX units & `\maxdimen` clamping (`SemDim`), `Color` (`dvips`, CSS, `rgb`/`RGB`/`gray`, `\definecolor`), `\enclose` / `\cancel` / `\bbox` key-value parsers, stroke-to-filled-contour geometry (`pict2e` arrowheads) |
| Symbols, Variants & OpenType Fonts | `symbols.rs`, `symbol_table.rs`, `variants.rs`, `font.rs`, `opentype.rs` | TeX symbol/delimiter/operator tables, Unicode Mathematical Alphanumeric Variant mapping, `MathFont` trait, bundled `NewCMMath` OpenType `MATH` + glyph outline reader |
| Composition IR & Wire Tapes | `ir.rs`, `tape.rs` | `IR_VERSION` (`1`), `EmUnit` (`Q16.16`), `Bounds`, `FontSlot`, `ThemeSlot`, `PaintToken`, `Frame`, `FrameRole`, `ChildItem`, `IrElement`, `Snapshot`, `RenderTape` (`FCTP`), `ShapeOutlines` (`FCGO`), `TapeDiff`, `EqMark`, `LinkArea`, spatial queries |
| Public Entry Points, Session & SVG | `render.rs`, `session.rs`, `svg.rs`, `stack.rs`, `error.rs` | `render_latex*`, `render_document*`, `render_latex_segments`, stateful incremental `Session` & `compile_math`, standalone `to_svg`, heap-backed `stack::Calls` recursion engine, `Error` |

### TeX / MathJax 4.1.3 / `amsmath` Package Capability Mapping

| Package / Capability | Primary Implementation Module(s) | Notes |
| --- | --- | --- |
| `base`, `ams`, `amsmath` extras | `semantic/commands.rs`, `semantic/env_grid.rs`, `equations.rs`, `symbols.rs` | Core TeX primitives, `amsmath` alignments/matrices, `\dots` (`\DOTSB`/`\DOTSI`/`\DOTSX`), `\hdotsfor`, `\intertext`, `\raisetag`, `\sideset`, `\genfrac`, `\operatorname` |
| `newcommand`, `configmacros`, `begingroup` | `semantic/mod.rs` (`MacroEnv`), `semantic/lower.rs`, `semantic/commands.rs`, `semantic/packages.rs` | Scoped `\def`, `\gdef`, `\edef`, `\xdef`, `\let`, `\newcommand`, `\newenvironment`, `\begingroup` / `\endgroup` isolation, host `macros` / `environments` options |
| `mathtools`, `empheq`, `cases`, `colortbl`, `extpfeil` | `semantic/commands.rs`, `semantic/env_grid.rs`, `semantic/extra_pkgs.rs`, `compose/rules.rs` | `\DeclarePairedDelimiter`, `\mathtoolsset`, `multlined`, `dcases`/`rcases`, `\Aboxed`, `\ArrowBetweenLines`, `\adjustlimits`, `\newtagform`/`\usetagform`, `empheq`, `numcases`/`subnumcases`, `\cellcolor`/`\rowcolor`/`\columncolor` |
| `physics`, `braket` | `semantic/extra_pkgs.rs`, `semantic/commands.rs`, `semantic/pkg_catalog.rs` | Full `physics.sty` 1.3 (`\qty`, `\abs`, `\norm`, `\eval`, `\dv`, `\pdv`, `\va`, `\vb`, `\grad`, `\mqty`, Dirac notation) and `braket.sty` (`\bra`, `\ket`, `\braket`, `\set`, `\Bra`, `\Ket`, `\Braket`, `\Set`) |
| `mhchem` | `mhchem/`, `semantic/commands.rs`, `compose/rules.rs` | `mhchemParser` 4.2.1 (`\ce`, `\pu`, `\bond`, `\tripledash`, Unicode math arrows/harpoons, linear `\mhchemtextchoice`) |
| `bussproofs`, `amscd` | `semantic/extra_pkgs.rs`, `compose/rules.rs` | `prooftree`, sequent `\fCenter` alignment, `\doubleLine`, `\dottedLine`, `\rootAtTop`; `CD` commutative diagrams (`@>>>`, `@<<<`, `@VVV`, `@AAA`, `@=`, `@\|`) |
| `color`, `colorv2`, `bbox`, `enclose`, `cancel`, `centernot` | `color.rs`, `enclose_util.rs`, `shapes.rs`, `semantic/commands.rs`, `compose/rules.rs` | LaTeX `xcolor`/`dvips` (`\color`, `\textcolor`, `\colorbox`, `\fcolorbox`, `\definecolor`), legacy non-standard `\color`, `\bbox`, `\enclose` notations, `\cancel`/`\bcancel`/`\xcancel`/`\cancelto`, `\centernot` |
| `textmacros`, `textcomp`, `unicode`, `verb`, `units`, `fontsizev3` | `semantic/lower.rs`, `semantic/commands.rs`, `semantic/extra_pkgs.rs`, `semantic/font_pkgs.rs` | Text-mode macros & embedded math, `textcomp` symbols, `\unicode`, `\verb`, `\unit` / `\units` / `\nicefrac` / `\unitfrac`, LaTeX `size10.clo` font sizes |
| `boldsymbol`, `upgreek`, `gensymb`, `bbm`, `bboldx`, `dsfont`, `mathrsfs` | `semantic/font_pkgs.rs`, `semantic/commands.rs`, `variants.rs`, `symbols.rs` | Bold math symbols/operators (`\boldsymbol`, `\pmb`), upright Greek, `\degree`/`\celsius`/`\ohm`/`\micro`, double-struck & script alphabets |
| `require`, `autoload`, `setoptions`, `tagformat`, `noerrors`, `noundefined`, `html`, `action`, `texhtml` | `semantic/pkg_catalog.rs`, `semantic/packages.rs`, `semantic/commands.rs`, `render.rs` | Dynamic package loading, in-formula `\setOptions` policy checks, template-based tag/number/ref formatting, error recovery boxes, static `\style`/`\toggle`/`\mathtip` handling |

### MathJax Browser / MathML Layers Deliberately Omitted

| MathJax Layer | Why `formula-core` Omits It |
| --- | --- |
| MathML DOM nodes & `NodeUtil.ts` | Strongly typed Rust `SemanticKind` and `Frame` / `IrElement` variants replace untyped MathML element trees and attributes. |
| `FilterUtil.ts` & node-list post-filters | MathML post-passes (`cleanStretchy`, `cleanAttributes`, `combineRelations`, `cleanSubSup`, `moveLimits`, `setInherited`, `checkScriptlevel`) are unnecessary: Stage 2 semantic lowering and Stage 3 Appendix G composition handle operator limits, stretchy delimiters, atom classes, and script levels directly. |
| `FindTeX.ts` | Scans HTML documents for math delimiters; host Markdown/document engines pass extracted formula strings to `formula-core`. |
| `data-latex` MathML source attributes | Parent-relative UTF-8 byte spans on `CstNode`, `SemanticItem`, `ChildItem`, and `FlatCmd` provide exact source mapping without DOM attributes. |
| `BussproofsUtil.ts` DOM re-measurement | MathJax lays out proof trees as MathML tables adjusted after browser measurement; `formula-core` computes exact `bussproofs.sty` premise/conclusion geometry directly in Stage 3. |

## Departures from MathJax

Each entry gives the input, what MathJax does, what formula-core does, and
the source that decides it.

| Input | MathJax | formula-core | Source |
| --- | --- | --- | --- |
| `\cfrac[c]{a}{b}` | Error: "Illegal alignment specified in \cfrac" | Centered fraction | amsmath.dtx: `\DeclareRobustCommand{\cfrac}[3][c]`; `c` is the default, and any letter other than `l` and `r` centers. |
| `a\hfill b` outside an alignment | Error: "Unsupported use of \hfill" | Accepted; the glue has nothing to fill | The TeXbook, chapter 25: `\hfill` is horizontal glue, allowed in math mode. |
| `\cellcolor`, `\rowcolor`, `\columncolor` in a `p`, `m` or `b` column's cell | Text in the cell's `\text{...}` | Act on the cell | colortbl.dtx: the commands work in a paragraph cell too. |
| `\hspace{--1em}`, `\MoveEqLeft[-1.5]` (whose `\hspace{-#1em}` is `--1.5em`) | Error: "Missing dimension or its units" | A run of signs, an odd number of `-` making it negative | The TeXbook, chapter 10: a number's `<optional signs>`. |
| `\begin{array}{p {4em}}`, a line break or tab before a column's argument | Error: "Missing dimension or its units for p column declaration" (only a space is skipped) | Skipped | TeX reads a line break and a tab as a space, which array.sty skips before an argument. |
| `\mathtoolsset{multlined-width=8em}` then `\begin{multlined}` without `[width]` | The set width is dropped | The set width | mathtools.dtx: `[pos][width]`, each optional, default to the `\mathtoolsset` keys. |
| `\text{a {\large b}}` (textmacros) | MathJax's text sizes (`\large` 1.095) | LaTeX's, as in math (`\large` 1.2) | LaTeX's `size10.clo`. |
| `\parbox{4em}{{\bf a\\b}}` | A group across `\\` | Each line in the groups open at its start | TeX: a group goes on past a line break. |
| `\hspace*{1em}` | Error: "Missing dimension or its units for \hspace" | `\hspace{1em}` | LaTeX's `\hspace*` is a space a line break does not remove; a formula has no such breaks. |
| A style switch in `spreadlines` (`\begin{spreadlines}{1em}\color{red}a\end{spreadlines}`) | Error: "Missing \end{spreadlines}" (the switch's item is taken for the environment's) | The switch ends with the environment | mathtools.dtx: `spreadlines` is a group. |
| `\begin{array}{c||c}` | An extra column of `\,` between the two rules | The two rules in one gap, `\doublerulesep` apart | array.sty: `||` is two rules separated by `\doublerulesep`. |
| `\centernot\implies` | Of the class of the argument's first atom (an Ord here, `\implies` starting with a space) | A relation | centernot.sty: `\centernot` is `\mathrel{...}`. |
| `\cellcolor` inside a group in a cell (`\frac{\cellcolor{red}a}{b}`) | Error: "Unsupported use of \cellcolor" | Colors the cell | colortbl.dtx: `\cellcolor` "can be placed anywhere in the tabular cell"; `\CT@cellc` sets the color with `\gdef`. |
| `\tiny`, `\large`, `\Large`, `\LARGE`, `\huge`, `\Huge` | 0.6, 1.095, 1.2, 1.44, 1.728, 2.074 | 0.5, 1.2, 1.44, 1.728, 2.074, 2.488 | LaTeX's `size10.clo` (5pt, 12pt, 14.4pt, 17.28pt, 20.74pt, 24.88pt at 10pt). `\Tiny`, `\SMALL`, `\Small` and `\HUGE`, which only MathJax has, keep MathJax's sizes. |
| `\scriptsize`, `\small`, `\LARGE`, `\huge`, `\Huge` with fontsizev3 | 0.7, 0.85, 1.73, 2.07, 2.49 (MathJax 3's) | 0.7, 0.9, 1.728, 2.074, 2.488 (LaTeX's, as without fontsizev3) | LaTeX's `size10.clo`, as above; fontsizev3's `\Tiny` (0.6), which LaTeX does not have, is kept. |
| bbm's, dsfont's and bboldx's fonts (`\mathbbm`, `\mathbbmss`, `\mathbbmtt`, `\mathds`, `\mathbb` and `\mathbfbb` with bboldx; bold, light and sans-serif versions) | MathJax's own fonts for each (`-bbm-bold`, `-ds-ss`, `-bboldx-light`, ...) | Unicode's double-struck letters and digits, for all of them | formula-core sets text in a Unicode math font, which has one double-struck alphabet (upright, of normal weight): the versions bbm.sty, dsfont.sty and bboldx.sty draw are not in it. |
| bboldx's Greek letters and delimiters (`\bbGamma`, `\bbpi`, `\bbLbrack`, ...) | The letter or delimiter in MathJax's bboldx font | Unicode's double-struck ℾ ℿ ⅀ ℽ ℼ and ⦅ ⦆ ⟦ ⟧ ⟪ ⟫ where it has one; the others as they are | As above; these are Unicode's double-struck Greek letters and brackets. |
| `\bfbblambda` | `ο` then `BB` (MathJax's map has `οBB` for `λ`) | `λ` | bboldx.sty: `\bfbblambda` is a bold λ. |
| `\unit[value]{unit}` with units | Undefined control sequence (MathJax names it `\units`) | The same as `\units` | units.sty defines `\unit`; `\units` is kept too. |
| `\nicefrac{num}{den}` | An `mfrac` with `bevelled`; the parts in `\mathrm` unless a font is given | nicefrac.sty's: the parts one style smaller, the numerator raised to the top of an `M`, a slash `\mkern-2mu` and `\mkern-1mu` from them; no font unless one is given (so `\nicefrac{a}{b}` is italic) | nicefrac.sty's `\@UnitsNiceFrac`, whose `#1` defaults to empty. `\unitfrac` gives `\mathrm`, as in both. With `ugly`, `\frac`, as in both. |
| Physical units | 7.2em to the inch (72pt); `ex` is .43em; `bp`, `dd`, `cc`, `sp` are errors (`Missing dimension or its units`) | TeX's: 72.27pt to the inch (`cm`, `mm` from it), `bp` (and `px`) 1/72in, `dd` 1238/1157pt, `cc` 12dd, `sp` 1/65536pt; `ex` .431em | The TeXbook, chapter 10; Computer Modern's x-height is 4.31pt. |
| Dimensions in `mu` (`\mkern3mu`, `\mskip`) | Converted to em when read, the same in every style | Kept in math units, smaller in script styles | The TeXbook, chapter 18: a `mu` is 1/18 of the quad of the current style's math font. |
| `x'\rm^2` (a superscript after primes that something else ended) | Nests: `(x')^2` | Error: "Double exponent: use braces to clarify" | The TeXbook, appendix B: `'` is `^{\prime}`; once it is done, `^2` is a second superscript on the same atom. (`x'^2` is `x^{\prime 2}` in both.) |
| A formula nested hundreds of levels deep | No bound (the browser's stack decides) | Error: "formula nested too deeply (more than 800 levels)", counting the items on every parser's stack and 2 more for each math parser but the formula's own (so about 800 groups or `\left`, 266 fractions, radicals or accents, 133 `\boxed`) | A bound so that every formula that parses also lays out in bounded stack and memory (TeX's own limits, such as `grouping levels=255`, bound it too). |
| The number of macro expansions | Counted per parser (`maxMacros` for each argument's parser) | Counted for the whole formula | A bound on the work a formula can make: per parser, nested arguments multiply it. |
| Dimensions past TeX's largest, `\maxdimen` (16383.99999pt): `\rule{1cm}{99999cm}`, `\kern`, `\Rule`, `\bbox`'s padding, `\enclose`'s lengths, `\xmathstrut`'s factors (below 16384) | As written, however large | `\maxdimen` (a factor 16383.99999), the value TeX goes on with after its error "Dimension too large" | The TeXbook, chapter 10: TeX takes no dimension of 2^30 sp or more. |
| `\hskip 1em plus 1fil minus 2pt` (glue with stretch and shrink) | Reads `1em`, and sets `plus 1fil minus 2pt` as letters | Reads the whole glue; outside an alignment it is its natural width | The TeXbook, chapter 12: `plus` and `minus` are part of the glue specification. |
| `\mathrel=` and `\mathrel{=}` (a math field, one token or a group) | Parsed alike | The token itself, or an Ord atom of the group's list | The TeXbook, chapter 17: a math field is a symbol or a math list in braces, and a braced list is an Ord atom (`{=}` is not a relation). |
| `\begin{array}{c|@{}c}` and other rules next to `@{}` or `!{}` | Adds `\hspace{.5em}` or `\hspace{.25em}` to the cells beside them, for the `\arraycolsep` MathML lacks | Adds nothing; the columns have `\arraycolsep` as LaTeX gives it | array.sty: `\arraycolsep` is on each side of a column, except beside `@{}` material, which a rule keeps it from. |
| `\begin{array}{>{x}c}\end{array}` (an empty first row) | No rows | One row, `x` | LaTeX's array has at least one row, and its template is set in it. |
| `\begin{array}[t]{c}`, and `[b]`, `[c]` | Accepted | Accepted (the parser this replaces rejected it) | LaTeX's array takes the position. |
| `\sqrt[\uproot{2}\leftroot{1}3]{x}` | Moves the degree by `n`/15 em | Moves it by `n` mu | amsmath.dtx: `\mskip\uproot@ mu`. |
| `\begin{eqnarray} a & b & c & d \end{eqnarray}` | Adds columns | Error: "Extra alignment tab has been changed to \cr" | LaTeX's eqnarray has three columns (`\@eqnarray`'s template), and TeX's error for a fourth. |
| `x + \eqalignno{a & b & (1) \cr}`, `\leqalignno` | Anywhere: a table whose rows with three cells are labeled | The whole formula, a display numbered by the third cells (as written, in math, in the margin); elsewhere "Erroneous nesting of equation structures" | The TeXbook, appendix B: `\eqalignno` is `\displ@y \tabskip\centering \halign to\displaywidth{...}`, an alignment of a display. |
| `\begin{array}{>{\left(}c<{\right)}} \begin{matrix}a\\b\end{matrix} \end{array}` | Error: "Missing \left or extra \right" (the inner `\\` ends the outer cell when the column's `<{...}` is placed) | Accepted | array.sty: `>{...}` and `<{...}` are in the template of the outer alignment; an inner environment's `\\` is in its own. MathJax's cell scan skips inner `array`s only. |
| `\eqalign`, `\eqalignno`, `\displaylines` with a cell too many | Adds columns | Error: "Extra alignment tab has been changed to \cr" | The TeXbook, appendix B: their templates have two, three and one columns (`\cases`' second column is text, whose `&` MathJax already rejects). |
| A display environment followed by more (`\begin{align}...\end{align}\ref{A}`) | Accepted | Error: "a numbered environment must be the whole formula" | Not TeX's: `LoweredFormula::equation` (`EquationEnvSpec`) models one top-level display equation environment per formula. |
| `\begin{array}{w{l}{2em}}` (array.sty's `w` and `W` columns) | Text in a box of the width | Math in a box of the width | array.sty: `w{align}{width}` is `\makebox[width][align]{$...$}`. |
| Text in `\text` and friends without textmacros: `a~b`, `{a}` | Shown as typed | `~` a no-break space; braces group and are not shown | The TeXbook, chapter 5 and appendix B: braces group, `~` is a tie. |
| `\operatorname{f}\limits_x` | `\limits` dropped | Limits above and below | amsmath.dtx: `\operatorname` is `\mathop{...}\nolimits`; a `\limits` after it wins. |
| `\idotsint` | Three atoms, `\int\cdots\int` | One operator | amsmath.dtx: `\MultiIntegral` builds the integrals as one `\mathop`. |
| `x\begin{spreadlines}{1em}...\end{spreadlines}`, `\large\begin{spreadlines}...`, `spreadlines` in `equation` | Error: "Erroneous nesting of equation structures" (its `SpreadLines` checks it is the formula's first thing, as for a display) | Accepted, a group | mathtools.dtx: `\newenvironment{spreadlines}[1]{\setlength{\jot}{#1}\ignorespaces}{\ignorespacesafterend}`, an ordinary environment. |
| Alignments in `spreadlines` | Its tables right inside it get more row spacing | Every amsmath alignment in it, however deep, has `\jot` the dimension | mathtools.dtx: `spreadlines` sets `\jot`, which amsmath's alignments use. |
| `\bra`, `\ket`, `\braket`, `\set`, `\Bra`, `\Ket`, `\Braket`, `\Set` | MathJax's own stack item and definitions (`\bra` is `{\langle {#1} \vert}`) | braket.sty's macros (`\bra` is `\mathinner{\langle#1|}`; `\Braket`'s bars are `\middle|` spaced by `\,`) | braket.sty. `\ketbra` and `\Ketbra`, which braket.sty lacks, are MathJax's. |
| `\DeclarePairedDelimiter`'s commands | Unstarred: `open body close`; starred: `\mathopen{\left open body \right close}\mathclose{}` | mathtools.sty's: `\mathopen{open}body\mathclose{close}`; starred `\mathopen{}\mathclose\bgroup\left open body\right close\egroup` | mathtools.dtx (`\MT_delim_default_inner_wrappers`, `\MT_delim_star_wrapper`). |
| `\vcentcolon` | Not defined (MathJax has `\vcentercolon`) | Defined, as `\vcentercolon` | mathtools.dtx: `\def\vcentcolon{\mathrel{\mathop\ordinarycolon}}`, which its colon relations use. |
| `f\colon A\to B` | A `mo` `:` of class punct: no space before it, a thin space after | amsmath's: `\mskip2mu`, an empty `\mathpunct` whose thin space `\nonscript\mkern-\thinmuskip` takes back, an Ord `:`, `\mskip6mu` | amsmath.dtx: `\renewcommand{\colon}{\nobreak\mskip2mu\mathpunct{}\nonscript\mkern-\thinmuskip{:}\mskip6mu plus1mu\relax}`. |
| `\big(` ... `\Bigg(` | A stretchy `mo` with `minsize` n×1.2/0.85 em (n = 1, 1.5, 2, 2.5), the same in every style | amsmath's `\bBigg@`: `\left` of a `\vcenter` n×`\big@size` tall (`\big@size` 1.2 times the height and depth of `(`), so the delimiter's size is TeX's for that height (90.1%, or 5pt short), and the box at least that tall about the axis; in a script the same height (`\big@size` is a dimension) | amsmath.dtx: `\def\bBigg@#1#2{{\hbox{$\left#2\vcenter to#1\big@size{}\right.\n@space$}}}`; the TeXbook, appendix G, rule 19 and `\delimiterfactor`/`\delimitershortfall`. |
| `multlined`'s gap with no `multlined-gap` set | 1em | `\multlinegap`, 10pt | mathtools.dtx and amsmath.dtx: `\multlinegap` is 10pt. |
| `\pmod{n}`, `\mod{n}`, `\pod{n}`, `\bmod` (with `ams`) | `\pod` without `\allowbreak`; `mod` an `mi` (`\mmlToken{mi}{mod}`); `\bmod` an `mo` with spaces | amsmath's: `\allowbreak` before `\pod`, `\pmod`, `\mod`; `\operator@font mod`; `\bmod` with `\nonscript\mskip-\medmuskip\mkern5mu` around it and `\penalty900` after it | amsmath.dtx. Its `\if@display` (18mu in a display) is a `\mathchoice`, as MathJax has it. |
| `\pmb{x}` (with `ams`) | `\rlap{#1}\kern1px{#1}` | amsbsy's: three copies, at -.8mu, at -.4mu raised .5mu, and in place; as wide as the argument, a relation or binary operator if it is one | amsbsy.dtx: `\pmb@` (`\binrel@@`). |
| `\varliminf`, `\varlimsup`, `\varinjlim`, `\varprojlim` | `\mathop{\underline{\mmlToken{mi}{lim}}}` and so on | `lim` set as `\lim` (`\operator@font lim`), the line or arrow under or over it | amsopn.sty's `\varlim@`. |
| `\adjustlimits\lim_{n}\max_{p}` | A template: each operator with the other's `\vphantom`, each limit with the other's | As mathtools.sty: the deeper operator decides (its limit as it is, the other operator and limit given its depth, the limit smashed), compared at layout; a superscript and `\limits` after it are the second operator's | mathtools.dtx: `\adjustlimits` compares `\dp` of the two operators set in `\displaystyle`. |
| `\mmlToken{mo}[lspace=1em]{x}` and other attributes | Set on the MathML element | Checked as MathJax checks them; only `mathvariant` is kept (`mo`'s spacing comes from its class, as TeX's) | Semantic IR (`SemanticNode`) carries no MathML DOM attributes. |
| `\xLeftarrow`, `\xRightarrow`, `\xLeftrightarrow`, `\xlongrightarrow`, `\xLongleftarrow` and the other long arrows, `\xleftrightharpoons`, `\xrightleftharpoons` | MathJax's spaces (`\xLeftarrow` as `\xleftarrow`'s); the long arrows as long as their labels | mathtools.sty's: `\ext@arrow 0055` and a `\ ` beside the labels for the double arrows, the long ones at least as wide as `\longrightarrow`, the harpoons two arrows each with its label | mathtools.dtx (`\xLeftarrow` is `\ext@arrow 0055{\Leftarrowfill@}{\ #1}{\ #2}`). |
| physics's automatic bracing, vector notation, operators and quick quad text (`\qty`, `\abs`, `\eval`, `\comm`, `\vb`, `\grad`, `\sin(x)`, `\qq`, ...) | MathJax's own: an `AutoOpen` item for `\qty(` that a `)` closes, `\vdot` a bold `mo`, and so on | physics.sty's: each command reads its arguments by its xparse specification and is replaced by what physics.sty expands it to (`\vdot` is `\boldsymbol\cdot`, `\sin(x)` is `\operatorname{sin}\mathopen{}\mathclose{\left(x\right)}`) | physics.sty 1.3, sections 2.1 to 2.7 (derivatives, Dirac notation and matrices too: `\dv`, `\pdv`, `\bra`, `\ev`, `\mqty`, `\imat`, `\dmat`, ...), with MathJax's checks of a matrix's size ("Invalid number"). `\flatfrac` stays MathJax's (MathJax has no `\slash`). Packages that `RenderOptions::packages` adds are looked up before the default ones (MathJax's `[name, priority]`), so physics's `\bra`, `\ket` and `\braket` replace braket's, which MathJax looks up first by its priority. |
| `\Aboxed{left & right}` and the commands `\MakeAboxedCommand` makes | `\rlap{\boxed{left{}right}}\kern.267em\phantom{left}&\phantom{{}right}\kern.267em`, after an empty cell if in a right one; `left` and `right` are parsed twice, so a definition in them is made twice (`Command \pq already defined`) and a label or tag counted twice | mathtools.sty's `\@Aboxed`: `\fboxsep` and `\fboxrule` (3.4pt) before `left` and after `right` (half the width of an empty box for a made command, whose box is `box{$\displaystyle left right$}`, or MathJax's `box{left{}right}` starred), the box hanging back over both cells from the end of the right one; the parts are measured in a group (their definitions undone, their labels and tags counted once) | mathtools.dtx: `\@Aboxed` measures `#1` and `#2` with `\settowidth` (in a group) and sets the box with `\llap`. |
| `\Aboxed`, `\ArrowBetweenLines`, `\MTFlushSpaceAbove` after a style switch in the cell (`\scriptstyle\Aboxed`) | Error: `can only be used in aligment environments` (the style item is on the stack) | Allowed | In TeX a style switch is not a group: the command is still in the alignment's cell. |
| `\ArrowBetweenLines` | The row keeps its number and the space around it | The row is not numbered (`\notag`) and `\lineskip` closer to the rows around | mathtools.dtx: `\ArrowBetweenLines` ends an empty row and takes back its `\baselineskip` and `\lineskip`, sets its row with `\notag` (outside `aligned`, `alignedat`, `gathered`), and ends it with `\noalign{\vskip-\lineskip}`. |
| `\MTFlushSpaceAbove` (and `\shortvdotswithin`) | The row keeps its number; the space is set, replacing a `\\[dimen]` | The row is not numbered, and the space is taken off what is there | mathtools.dtx: `\MTFlushSpaceAbove` is `\notag` (outside the inner environments), `\\` and `\noalign{\vskip-...}`, skips added to the others; `\MTFlushSpaceBelow` is `\\` and `\noalign{\vskip-...}`. |
| physics without ams (`packages: base, physics`): `\vb*{a}`, `\Re` | Its own nodes, needing no other package | physics.sty's definitions, which use `\operatorname` and `\boldsymbol`: loading physics loads `ams` and `boldsymbol` first (package dependencies in `pkg_catalog.rs`) | physics.sty: `\RequirePackage{amsmath}` (which loads amsopn and amsbsy). |
| `\quantity\bigg a`, `\qty\Bigg ab`, `\quantity\bigg\sin` (a size and no bracket) | Error: "Missing or unrecognized delimiter for \bigg" | `()`, unsized, then what follows | physics.sty's `\@quantity`: with no `g o d() d||` argument it gives `()`; the size only sets `\ltag` and `\rtag`. |
| `\braket \frac{a}{c}|b` (no braces) | The braket item takes what follows up to the end | `\frac` is the argument (`\mathinner{\langle{\frac}\rangle}`): an error | braket.sty: `\braket#1` takes one token without braces. |
| `\begin{alignat*}{2}&& a &= b &&\\...` (five cells in `alignat{2}`) | Accepted | Error: "Extra & on this line" | amsmath.dtx: `alignat{n}` has `2n` columns, and `\maxfields@` reports `\extra@` for more. |
| `\begin{array}{cW{c}{1cm}c}a&b}&c...` (an unmatched `}` in a table with a `W` column) | Error: "MathJax internal buffer size exceeded; is there a recursive macro call?" | Error: "Extra close brace or missing open brace" | The `}` closes nothing: the error TeX and MathJax give for it elsewhere. |
| `\newenvironment{error}{\begin{error}}{\end{error}}\begin{error}...` | Error: "MathJax maximum substitution count exceeded; is there a recursive macro call?" | Error: "formula nested too deeply (more than 800 levels)" | Each `\begin{error}` nests an environment: the nesting bound above is reached before the bound on substitutions. |
| `\begin{align}a\label{A}\\ c\label{B}\end{align}` with `tags: none` | Error: "Multiple \label" | Accepted: each row has its label | amsmath.dtx: a `\label` per line of `align`; numbering (`tags`) does not change that. |
| `\begin{align}a\label{A}\\ b\label{A}\end{align}` | Error: "Multiple \label" | Error: "Label 'A' multiply defined" | LaTeX's `\@newl@bel`: "Label `A' multiply defined". |
| `\begin{array}{c<{+1}}\cramped{x}\end{array}` (a control word beginning with `\cr` in a cell) | The cell's text ends at `\cr`: `+1x` | `\cramped` is one control word: `x+1` | The TeXbook, chapter 3: a control word is `\` and all the letters after it. |
| `\newcommand{\hlinefoo}{x}\begin{array}{c<{+1}}\hlinefoo\end{array}` (a control word beginning with `\hline`, `\hdashline` or `\hfil` at a decorated cell's start) | `\hline`, then `foo`: a rule and `foo+1` | `\hlinefoo`: `x+1` | The TeXbook, chapter 3: a control word is `\` and all the letters after it. |
| `\begin{array}{c<{+1}}\verb\|&\|\end{array}` (an `&` in `\verb` text in a decorated cell) | The `&` ends the cell: `\verb\|+1&\|` | Verbatim text: `&` then `+1` | The TeXbook, chapter 7 and LaTeX's `\verb`: its text is read as other characters, so an `&` in it is no alignment tab. |
| `\medspace`, `\Hat`, `\DOTSB`, `\hdotsfor`, `\intertext`, `\displaybreak`, `\raisetag` and amsmath's other commands MathJax lacks (with `ams`) | Error: "Undefined control sequence" | amsmath's (see [Features from amsmath](#features-from-amsmath)) | amsmath.dtx. |
| tagformat's options `number`, `tag`, `ref` | JavaScript functions (`number: n => 'A' + n`, `tag: t => ['[', t, ']']`) | Templates, strings in `RenderOptions::package_options["tagformat"]`: `number` with `{n}` for the number (`A{n}`), `tag` and `ref` with one `{tag}` for the tag (`[{tag}]`, `**{tag}**`; an error without it). `tag` splits at `{tag}` into the default tag form (mathtools' `\newtagform` structure); the number a template makes is plain text (MathJax parses it as `\text{...}`) | A host's options are plain data in every binding (C, Swift, Kotlin, JSON), which cannot carry functions. |
| tagformat's options `id` and `url` | Functions making the MathML `id` of a tag and the URL of a reference | Error (`Error::Options`): "tagformat's 'id' option is not supported" | formula-core makes no MathML: a tag has no id, and a reference's link is its label (`LinkArea::label`). |
| `\newtagform{b}{<}{>}\usetagform{b}` with tagformat loaded | The tag form ignored: tagformat's `Tags` class, configured after mathtools' (priority 10), replaces its `formatTag` | The form numbers the equations; `\usetagform{default}` (or none) is tagformat's `tag` template; `\eqref` takes the `ref` template if one is given, the form in effect if not | mathtools.dtx: `\usetagform` sets the tag form in any document; tagformat has no LaTeX counterpart, and its `tag` is the document's default form. |
| `\setOptions{maxMacros=100000}`, `\setOptions{maxTemplateSubtitutions=...}`, `\setOptions{packages=...}` (setoptions) | Accepted: its list of the jax's options a formula may not set has `maxMaxros` and `package` (misspelled), so a formula can raise its own bound on macro expansions (and the formulas after it in the page: a large value hangs a recursive macro for as long as it allows) | Error: "Option "maxMacros" is not allowed to be set" (MathJax's `TeXOptionNotSettable`); `maxBuffer`, `tags` and MathJax's others too | MathJax's intent (its list names `maxMaxros` and `package`): the jax's bounds are the host's. A host may still allow one (`allowOptions.tex.maxMacros = true`). |
| `\setOptions[ams]{multlineWidth=50%}`, `\setOptions{tagIndent=1em}`, `\setOptions[textmacros]{packages=...}` and any option formula-core does not read while it parses (setoptions) | Set: MathJax's output uses `multlineWidth`, `multlineIndent`, `tagIndent`, `tagAlign` and the like; options read when a package is configured are set to no effect | Error: "Option "multlineWidth" of package "ams" has no effect when set in a formula" (`OptionNoEffect`). The options that take effect are the jax's `tagSide` (which moves the formula's tags, as `RenderOptions::tag_side` does, and must be `left` or `right`: "Value for key 'tagSide' is not of the expected type"), mathtools' (`\mathtoolsset`'s, checked as it checks them, and `allow-mathtoolsset`), units' `loose` and `ugly`, physics' `italicdiff` and `arrowdel`, bbm's `bold`, dsfont's `sans`, bboldx's `bfbb` and `light`, noundefined's `color`, `background` and `size` | formula-core's layout has no counterpart for those options (amsmath's `multline` has `\multlinegap`); an option that silently does nothing would hide the mistake. |
| `\setOptions[ams]{operatornamePattern=/^[a-z0-9]+/i}` (a value `/re/flags`, setoptions) | Set to a `RegExp` | Error: "Option "operatornamePattern" can't be set to a regular expression" (`RegExpNotSupported`) | formula-core reads no option as a regular expression (amsmath's `\operatorname` has no pattern). |
| setoptions' `filterPackage`, `filterOption` and `filterValue` options; its `allowOptions` | Functions a page may replace; `allowOptions` a nested object | Not options: the package's own functions, which read the policy (`allowPackageDefault`, `allowOptionsDefault`, `allowOptions`). A host gives `allowOptions` with dotted keys in `RenderOptions::package_options["setoptions"]` (`allowOptions.ams = true`, `allowOptions.ams.multlineWidth = true`) | A host's options are plain data in every binding. The suite's 3 inputs that replace the functions are left out. |
| `\dots\sum`, `\dots\int`, `\dots\implies` and `\dots` before the other commands amsmath marks with `\DOTSB` or `\DOTSI`, or a macro the user defines with a mark (with `ams`) | `\ldots` (an operator is not a binary operator or a relation) | `\dotsb`, `\dotsi` (`\dotso\,` for `\DOTSX`) | amsmath.dtx: `\mdots@@` looks for `\DOTSB`, `\DOTSI` and `\DOTSX` at the start of the next command's definition (`\gdef\sum{\DOTSB\sum@\slimits@}`). |
| `\href{url}{math}`, `\class{name}{math}`, `\cssId{id}{math}`, `\data{key=value,...}{math}` (html) | The attribute (`href`, `class`, `id`, `data-key`) on the body's MathML node, for the page | The body, typeset; the attribute dropped (`\data`'s keys still checked: "Invalid HTML attribute: %1") | formula-core lays out a formula and makes no HTML or MathML. hyperref's `\href` typesets its text; the link is the PDF's. |
| `\style{css}{math}` (html) | The CSS on the body's node, for the browser | The style on the node itself (`SemanticKind::Boxed`): the atom keeps its class, scripts and limits; `color` draws it in the color; `background` and `background-color` behind it as `\bbox[color]` draws them; `border`, `border-width`, `border-style`, `border-color` as `\bbox`'s style draws them; CSS's color names and hex values only; every other declaration (and a value that cannot be read) dropped | formula-core has no CSS layout: what it draws of CSS is what `\bbox` draws. |
| `\style{color:red}{\style{color:blue}{x}}`, and `\style` on a body that is one `\style`d node | The two styles merged on one node, the outer's after the inner's (`red`) | The inner style inside the outer (`blue`) | CSS: an element's own style wins over the one it inherits. |
| `x\class{c}{+y}`: a body of more than one atom in `\href`, `\class`, `\cssId`, `\data`, `\style`, and a state of `\toggle` or `\mathtip` | An `mrow`, spaced as its children would be outside it (`+` binary) | A braced `SemanticKind::Row`, an Ord atom (as `{+y}`) | Semantic IR has no ungrouped `mrow` that its neighbours space through; a braced list is an Ord atom (the TeXbook, chapter 17). A body of one atom keeps its class in both. |
| `\toggle A B C \endtoggle` (action) | An `maction` whose state a click changes | The first state, which MathML shows of it before any click (`selection` is 1); the other states are parsed and dropped | formula-core lays out a static formula. |
| `\mathtip{A}{B}`, `\texttip{A}{text}` (action) | An `maction` that shows `B` (or `\text{text}`) on hover | `A`; the tip is parsed and dropped | formula-core lays out a static formula. |
| `allowTexHTML: true` (texhtml), and `<tex-html>...</tex-html>` with it (6 testsuite inputs) | The tag's HTML put in the formula as it is, for the browser to lay out | The option cannot be set: `Error::Options` (`RenderOptions::package_options`); with `false`, the only value, `<` is `<` and the tag the characters typed, as in MathJax | Laying out HTML needs an HTML layout engine, which a math core does not have, and the option puts unfiltered HTML in the output, which is why MathJax ships it off. |
| `\begin{CD}...\end{CD}`'s cells and rows | Display style; `rowspace` (5pt) between rows, and a strut 8.5pt high and 2pt deep in the first cell of each object row | Text style; rows `\baselineskip` 20`\ex@` (2em) apart, at least `rowspace` (as `\lineskip` and `\lineskiplimit`) between them; `colspace` between columns, for the `\enskip` beside amscd.sty's horizontal arrows | amscd.sty: `\vcenter{\baselineskip20\ex@ \lineskip3\ex@ \lineskiplimit3\ex@ \halign{&\hfill$#$\hfill\crcr ...}}`; a `$...$` cell of an `\halign` is in text style. |
| `@>a>b>`, `@<<<` in `CD` | A stretchy `mo` at least `harrowsize` (2.75em) long and as long as its column, the labels padded `+.67em` | `\mathop{\hbox to w{\rightarrowfill@}}\limits^{a}_{b}`, `w` the largest of `\minCDarrowwidth` and the labels set as `\scriptstyle\;{a}\;\;`: each arrow as long as it needs (the `harrowsize` option's default is amscd.sty's 2.5pc) | amscd.sty's `\atdef@>` and `\minCDarrowwidth2.5pc`. |
| `@VaVbV`, `@AaAbA`, `@\|` in `CD` | A stretchy arrow (or `∥`) as tall as its row, at least `varrowsize` (1.75em); the labels raised .125em | `\Big\downarrow` (`\Big\Vert`), or `\minCDarrowheight` (MathJax's) if taller; the labels `\llap{$\vcenter{\hbox{$\scriptstyle a$}}$}` and `\rlap{...}` | amscd.sty's `\atdef@ V`, `\atdef@ A`, `\atdef@\|`. |
| `@=` in `CD` | A stretchy `=` at least `harrowsize` long | Two rules `\minCDarrowwidth` long, `2\ex@` apart, on the baseline | amscd.sty: `\mathrel{\vbox{\hrule\@width\minCDarrowwidth\vskip2\ex@\hrule\@width\minCDarrowwidth}}`. |
| `\begin{numcases}{f(x)=} 1 & if $x>0$ \\ 0 & else \end{numcases}` | Rows .2em apart in text style; the left-hand side and a stretchy `{` with `\,` in a column of the table | The first column in display style, the second text after a `\quad`, at `\normalbaselines` with `\jot` after each `\\`; the left-hand side (`\displaystyle{#1{}}`) and `\left\lbrace\vcenter to h{}\,\right.` (`h` the rows' height and depth, at least 1.5em) in a 10pt box before them | cases.sty's `numcases` (`\numc@dispstyle` is `\displaystyle`). |
| `\&`, `\}` in numcases' and subnumcases' text column; `\{`, `\}` in a group in it (`{A \} B}`) | Read again as a tab or a brace: "Extra alignment tab in text for numcase environment", "Extra close brace or missing open brace"; in a group, counted as braces ("Extra close brace or missing open brace", "Missing \end{numcases}") | The characters `&`, `{`, `}` | cases.sty: the text column is ordinary text, where `\&`, `\{` and `\}` are characters. (MathJax's scan looks at commands only outside groups, and moves on by the command's name from the backslash, onto its last character.) |
| `subnumcases` | Rows numbered `1a`, `1b` with `tags: 'cases'`, as other rows with the other tags | Rows numbered `1a`, `1b` whenever rows are numbered | cases.sty's `\subnumcases` (`\subequations`). |
| A `\label` in `numcases`' left-hand side | The number the tags give the left-hand side after the rows | The first numbered row's (for `subnumcases` too, where cases.sty gives the main number, which `EquationEnvSpec` has no separate header row for) | cases.sty: `\refstepcounter{equation}` before the left-hand side. |
| `\empheqlbrace` and the other delimiters of empheq | A stretchy `mo`, as tall as the cell's row; the `big` ones the same | empheq.sty's `\left\lbrace\mkern-\thinmuskip\vphantom{display}\right.\kern-\nulldelimiterspace` (mirrored for a right one), an Inner atom, with `\delimiterfactor` 950 and `\delimitershortfall` 1pt; the `big` ones the same (they also cover the `innerbox`, which MathJax does not have); as small as can be outside an `empheq` | empheq.dtx's `\EQ_declare_left_delimiter:nnnn`, `\EmphEqdelimiterfactor`. |
| `\begin{empheq}[left=L\Rightarrow]{align}...` | `left` and `right` in columns of the table, spanning its rows | `left` and `right` in text style beside the display, which takes part in their spacing as an Ord (the space after `\Rightarrow`); the display width less theirs for `align`'s columns; the tags beside the whole of it, sides included (on lines of their own when they do not fit) | empheq.dtx: `$\EQ_left_side:\EQ_innerbox:{display}\EQ_right_side:$`, `\EQ_modify_linewidth`; the tags set apart (`\EQ_typeset_tags:`) and placed as one `\tag*` of the `equation*` around the display (`\EQ_place_tag:N`). |
| `\intertext` in `empheq` | Error: "Undefined control sequence \intertext" (MathJax has no `\intertext`) | Error: "You cannot use \intertext inside the \`empheq' environment, as \`empheq' creates an unbreakable box" | empheq.dtx's `\EQ_intertext:`. |
| `\ce{A -> B}`, `\ce{A <=>> B}`, `\ce{A\bond{~-}B}` and mhchem's other arrows and bonds | Characters of MathJax's mhchem font (U+E408 to U+E42E, its Private Use Area): `\mhchemlongrightarrow`, `\tripledash`, `\mhchemBondTD`, ... | The same PUA codepoints in `SemanticKind::Sym`, drawn in Stage 3 from the math font's arrows and harpoons (`⟶`, `⟵`, `⟷`, `⇌`, `⇆`, `→`, ...; `<=>>` and `<<=>` as `⇀` over `↽`, one half as long as the other) and from rules (`\tripledash` three dashes as wide as a `−`, the bonds `-` lines `.1em` and `.2em` from the axis, as mhchemParser's TeX for them places them) | formula-core sets math in a Unicode math font, which has no mhchem font; mhchemParser's TeX (`{\rlap{\lower.2em{-}}\rlap{\raise.2em{\tripledash}}-}` and so on) says where the lines go. |
| `\ce{A ->[x][y] B}` (mhchem's extensible arrows, `\mhchemxrightarrow` and friends) | MathJax's `xArrow` spaces: each label padded by MathJax's `l` and `r` | amsmath's `\ext@arrow`, with MathJax's `l` and `r` as the spaces the labels are measured with, and the labels set as amsmath sets those of an arrow pointing the same way (`0359`, `3095`; `3399` both ways) | amsmath.dtx: `\ext@arrow`, as formula-core's other extensible arrows. |
| A `\pu`'s fractions (`\pu{J//mol K}`, and mhchem's other fractions) | mhchemParser writes each as `\mathchoice{\textstyle X}{X}{X}{X}`, `X` four times, with the fractions before it in its numerator and any `\pu` in it made into TeX again in each copy: n fractions are 4^n times as long (`\pu{a//a//a//a//a//b}`, 16 bytes, is 46 KB of TeX; ten fractions 47 MB; twenty, longer than JavaScript's longest string; four nested `\pu`s, 45 bytes, take 4.7 s in Node) | Each written once, `\mhchemtextchoice{X}` (a command of formula-core's, which sets as that `\mathchoice` does: `\textstyle X` in display style, its style switch lasting after it as TeX's does, and `X` in the others), so the TeX grows with the input linearly | The same layout, checked on every case of `crates/formula-core/testdata/mhchem/cases.tsv` in the four styles (`compact_tex_sets_as_mhchemparsers`); only the TeX's length changes. |
| `\ce` and `\pu` whose TeX, all of a formula's together, is longer than `maxBuffer` and 256 times the formula (`\ce{^{\pu{\ce{^{\pu{...}}Y}}Y}`, whose superscripts mhchemParser writes twice, so each `\pu` is made into TeX twice as often as the one around it) | No bound | Error: "MathJax internal buffer size exceeded; is there a recursive macro call?" | A bound on the work a formula can make, as for macros, and for the whole formula, as `maxMacros` is: a bound for each `\ce` alone lets nested ones multiply it. |
| `\ce` nested in `\ce` (and mhchem's other recursion) as deep as the nesting bound; a chain of inferences in a proof tree as long | No bound | Error: "formula nested too deeply (more than 800 levels)": mhchemParser's recursion and the depth of a proof's inferences count as the formula's nesting | The nesting bound above: what parses lays out in bounded stack and memory. |
| bussproofs' proof trees (`prooftree`) | MathML tables: each formula padded by `.5ex`, the labels' `mpadded` beside the rule, `balanceRules` moving each conclusion over its line's middle once measured | bussproofs.sty's: each formula with `\ScoreOverhang` (4pt) on each side, the line from the first premise's conclusion to the last's (or the conclusion's, if wider), `\extraVskip` (2pt) above and below it, the conclusion centered under it (`\joinUnary`, `\joinBinary`), hypotheses `\defaultHypSeparation` (.2in) apart, labels `\labelSpacing` (3pt) from the line and centered on it, `\rootAtTop` trees upside down, and the tree lowered by half its height less 3pt (`\DisplayProof`) | bussproofs.sty 1.1. |
| `\Axiom$\Gamma\fCenter\Delta$` and the `Inf` forms with `\fCenter` | A three-column table: the parts `.5ex` from the middle column (`\fCenter`, parsed apart), the centers of a chain of unary inferences' sequents aligned | bussproofs.sty's: `\hbox{$\mathord{\Gamma}\fCenter\mathord{\relax}$}` then `\hbox{$\Delta$}`, the formula's center where the first box ends, so every inference aligns it (a unary one with its premise's center, the others centered on their premises) | bussproofs.sty 1.1: `\Axiom`, `\buildConclusion`; its `\fCenter` is `\relax`, as MathJax's. |
| `\doubleLine`, `\dottedLine`, `\alwaysDoubleLine`, `\alwaysDottedLine` (with bussproofs) | Error: "Undefined control sequence" | bussproofs.sty's: two lines `\raise2pt` apart; dots `\hbox to4pt{\hss.\hss}` (`\xleaders`). Provided by the `bussproofs` package (`pkg_catalog.rs` / `extra_pkgs.rs`), lowering to `ProofLineSpec::{Double, Dotted}` | bussproofs.sty 1.1 (`\buildDoubleScore`, `\dottedScoreFiller`). |
| `{\color{red}x\over y}`, `{a\color{red}x\over y}`, `{\large a\over b}`, `{a\large b\over c}`, `{\rm a\over b}` | The switch ends at `\over`, covering only what follows it in the numerator (`StyleItem` and `ColorItem` close at `\over`) | The color, size or font lasts to the end of the group: the rule and the denominator are in it, while what came before the switch in the numerator is not (a math style switch such as `\displaystyle` stays in the numerator in both, as a TeX style node in its math list) | The TeXbook, chapters 17 and 26 (`\over` splits the math list, not the group; `\fam` and font sizes are group assignments), and LaTeX's `color.sty` (`\color` pushes a color special and restores it at the end of the group with `\aftergroup\reset@color`). |
| `{\color{red}x\atopwithdelims() y}`, `{\color{red}a\choose b}` | Neither delimiter is colored (`\color` wraps `x` only) | The left delimiter keeps the color at the group's start, and the right delimiter (with `x`, any rule, and `y`) takes `red`; a size switch (`{\large a\choose b}`) sizes both delimiters | `tex.web` (`fin_mlist` sizes both fraction delimiters at the end of the group) and `color.sty` (the color special is in the numerator, after the left delimiter, and `\aftergroup\reset@color` restores the color after the right delimiter). |
| `\left(\scriptstyle a\middle\|b\right)`, `\left(\color{red}\large a\middle\|b\right)`, `\left(\rm a\middle\|b\right)` | `\Middle` closes `StyleItem`, `ColorItem` and font/size items at `\middle\|`, so `\scriptstyle` never reaches `b` and `\color{red}`/`\large` do not apply to `\|` | Math style switches (`\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle` — `style_node`s spliced onto the single `\left..\right` math list) persist across `\middle` into `b`, whereas group-scoped declarations (`\color`, `\large`, `\rm`, local `\def`/`\let`) apply up through `\middle\|` and reset to `\left`'s entry state for `b` and `\right)` (takes effect at the Phase 3 cutover) | `etex.ch` `[48.1191]` (`q := fin_mlist(p); unsave; push_math(math_left_group); link(head) := q; tail := p`) and LaTeX `color.sty` (`\aftergroup\reset@color` fires on `unsave` at `\middle`). |
| `{\def\a{x}\tag{$\a$}\label{eq}}\ref{eq}`, `\def\a{x}\tag{$\a$}\label{eq}\def\a{y}\ref{eq}` | The tag's TeX is re-parsed where `\ref{eq}` stands: in the first formula `\a` is undefined outside the group (literal fallback); in the second `\ref{eq}` takes the later definition `y` (`y (x)`) | The tag's bindings are captured when `\tag` / `\label` is evaluated, so both backward and forward `\ref` and `\eqref` — inside or outside the group, and after a later redefinition of `\a` — render `x (x)` (takes effect at the Phase 3 cutover) | LaTeX2e `ltxref.dtx` (`\label` writes `\@currentlabel` with `\protected@write`, expanding macros at the `\label` site; `\ref` typesets the recorded expansion). |
| `\def\a{x}\edef\b{\a}\def\a{y}\b`, `\edef\c{\noexpand\a}` (with `newcommand`); `{\def\a{x}\xdef\b{\a}}\b` (with `begingroup`) | Error: "Undefined control sequence \edef" (and `\xdef`, `\noexpand`) | `\edef` (in `newcommand`, alongside `\def`) and `\xdef` (in `begingroup`, alongside `\gdef` and `\global`, governed by `begingroup.allowGlobal` on `"edef"`) recursively expand expandable user macros in the replacement text at definition time under `maxMacros` and `maxBuffer`; `\noexpand` inside an `\edef` or `\xdef` body inhibits one expansion step, while unexpandable tokens — primitives, built-in symbols and commands, `#1`..`#9`, and `\let` aliases to built-in commands, delimiters or characters (`\let\saved\alpha\edef\foo{\saved}\def\saved{y}\foo` renders `y`) — remain unexpanded tokens (takes effect at the Phase 3 cutover) | The TeXbook, chapter 20 (`\edef`, `\xdef`, `\noexpand`), and `tex.web` `[473]`–`[478]` (`scan_toks(false, true)` expands only `cur_cmd > max_command` and retains `cs_token_flag + cur_cs` for unexpandable control sequences). |
| `\providecommand{\f}[1]{(#1)}`, `\providecommand*{\f}{x}` (with `newcommand`) | Error: "Undefined control sequence \providecommand" | Provided by `newcommand`: defines the macro (as `\newcommand` does) if the control sequence is currently undefined or `\let` to `\undefined`, and leaves any existing user or active built-in command unchanged after parsing and validating the declaration's arguments (takes effect at the Phase 3 cutover) | LaTeX2e `ltdefns.dtx` (`\providecommand`). |
| `\mathop{f}\displaylimits_a^b`, `\int\limits\displaylimits_a^b` (with `base`) | Error: "Undefined control sequence \displaylimits" | Provided by `base` alongside `\limits` and `\nolimits`: sets TeX's display-only limit placement on an `Op` atom (limits above and below in `\displaystyle`, side scripts in `\textstyle`, `\scriptstyle` and `\scriptscriptstyle`) (takes effect at the Phase 3 cutover) | The TeXbook, chapter 17 (`\displaylimits`). |
| `\def\d{(}\left\d x\right)`, `\def\d{\langle}\big\d`, `\def\d{(}\big{\d}`, `\def\d{(}{a\overwithdelims\d ) b}`, `\def\d{(}\genfrac{\d}{)}{0pt}{}{a}{b}` | Error: "Missing or unrecognized delimiter" (only `\let\d=(` is accepted as a delimiter control sequence; user macros are not expanded) | Expandable user macros in delimiter slots (`\left`, `\middle`, `\right`, `\big`..`\Bigg`, `\overwithdelims`, `\atopwithdelims`, `\abovewithdelims`, `\genfrac`) are expanded before delimiter lookup, while non-delimiter definitions and `\let\lbrace=\undefined` still shadow built-in delimiters without restoring them (takes effect at the Phase 3 cutover) | `tex.web` `[1160]` (`scan_delimiter` calls `get_x_token`, expanding macros before inspecting the delimiter token) and `amsmath.dtx` (`\bBigg@`, `\genfrac`). |

## Checking it

`crates/formula-core/testdata/mathjax-suite/suite.tsv` holds the
testsuite's inputs whose packages formula-core has (2910 of 2949), each
with MathJax 4.1.3's own result: `scripts/mathjax-suite/update.sh` runs
the testsuite's tests in Node to record their inputs, then runs each
input in MathJax with its packages and options (the tests check some
errors as a rendered `merror`, not as a thrown error; bussproofs, which
measures its trees, with MathJax's SVG output jax). Inputs whose
options are functions are left out, except tagformat's: `select.py`
writes each of its tests' functions by hand as the templates
formula-core takes (`n => 'A' + n` is `number: "A{n}"`), and `truth.mjs`
turns them back into functions for MathJax. The begingroup tests' own
`formatError`, which throws the error as the recording does anyway, is
left out, and their `retry` package (`\retry` asks for a retry the first
time, as `\require` would, and does nothing on the retry) is defined in
`truth.mjs` as the tests define it, each input converted with
`mathjax.handleRetriesFor`, and in formula-core's package catalog (`pkg_catalog.rs`) as
a `\retry` command that does nothing, since formula-core never retries: those
records check that formula-core gives what MathJax gives once it has
retried. The test
`semantic::packages::suite_tests::mathjax_testsuite_differs_only_where_recorded` parses every
record and requires the records where formula-core differs to be exactly
those of `crates/formula-core/testdata/mathjax-suite/differences.tsv` next to it (47): each is a departure above
(`OPTIONS:` where formula-core refuses the record's options).
`semantic::packages::suite_tests::testsuite_semantic_nodes_have_valid_spans`
checks every `SemanticNode` and `SemanticItem` span on the same records.

mhchem's translation of mhchemParser is checked against mhchemParser
itself, run in Node (`scripts/mhchem`): `crates/formula-core/testdata/mhchem/tables.tsv` has
its patterns' sources and its machines' transition tables as it builds
them, which `mhchem::tests` compares with the translation's, and
`crates/formula-core/testdata/mhchem/cases.tsv` the TeX it writes for 3073 inputs (the
examples of mhchem's manual, mhchemParser's own tests, the formulas of
MathJax's mhchem testsuite, inputs at the edges, and random strings of
mhchem's tokens), which the translation must write identically, errors
included. `FORMULA_CORE_MHCHEM_CASES` names more such files to check
(`node scripts/mhchem/cases.mjs ... 200000` writes 165 144 cases, all
identical when this was written).

The public entry points and incremental `Session` are fuzzed with cargo-fuzz
(`fuzz/`, built apart from the workspace with nightly Rust): one-shot
compilation, `noerrors` recovery, multi-formula document rendering,
arbitrary `Session::edit` streams (checked for bit-exact equivalence
against cold `compile_math`), and `mhchem`'s `\ce` and `\pu` on any
argument. A target fails on a panic, a stack overflow, a formula taking
more than 20 seconds or 3 GB, or a `Snapshot` / `RenderTape` breaking
the Composition IR's invariants (out-of-bounds `EmUnit` dimensions,
`[ink_start, ink_end]` failing to enclose `[0, bounds.width]`, or
mismatched recovery output), and exercises inline segments, spatial
queries (`hit_test`, `caret_rect`, `selection_rects`), and SVG emission.
`scripts/fuzz/corpus.py` seeds the targets with the testsuite's records
(for document rendering, also each test's records in order) and mhchem's
cases, and writes the dictionary of the testsuite's control sequences
(`fuzz/tex.dict`). CI fuzzes each target for a minute, on inputs of up
to 2 KB. Each problem found is a test in `crates/formula-core/tests/stress.rs`: `\pu`'s
fractions, nested `\ce` and `\pu`, and the bound on dimensions (see the
departures), and mhchem's replacements in long TeX.

How much work the public entry points and incremental `Session::edit`
steps do is counted in instructions (`crates/formula-core/benches/render.rs`, with gungraun,
which runs each benchmark once in Callgrind): cold font setup and empty
formula compilation, common formulas in display and inline style, long
ones at three lengths each (a sum, a matrix, an `align`, a continued
fraction nested to 200, so that a count growing faster than the length
shows), incremental keystroke edits inside deep fractions and large
matrices, mhchem's `\ce` and `\pu` and a reaction of up to 100 steps, a
document of 102 formulas with labels and references, and line breaking,
scaling, segments, `FCTP`/`FCGO` encoding, and debug SVG. Each benchmark
warms the font uncounted first; the count is of the measured run. An
instruction count, unlike wall time, is repeatable from run to run (two
runs of the same code differ by at most 0.13%, from hash map seeds), so
on a pull request CI (`perf.yml`) counts the base's, then the pull
request's, and fails where a benchmark grew by more than 1%.

## Checking the layout

`crates/formula-core/tests/layout.rs` compares the Composition IR layout with TeX's.
`crates/formula-core/testdata/layout/formulas.tsv` lists 185 formulas (atoms, spacing,
scripts, fractions, roots, large operators, delimiters, accents, over-
and underset, arrays, and real formulas), each in display or text style.
`scripts/layout/tex.py` sets each as `\hbox{$...$}` with XeLaTeX
(unicode-math, amsmath, mathtools, xcolor) in the very font file
formula-core bundles, reads TeX's `\showbox` back from the log, and
writes `tex.tsv`: the box's width, height and depth, and every glyph (its
id, size and baseline origin, with its advance and bounds from fontTools)
and rule, in em. XeTeX is the reference because its math is tex.web's
with the OpenType MATH constants in place of the fonts' parameters, the
rules formula-core follows; LuaTeX's OpenType math is its own (no italic
correction at the end of a formula, no limit kerns). The text font is
Latin Modern Roman (one file, so that scripts do not switch to its 7pt
and 5pt designs), whose glyphs are compared by character.

The test composes each formula into a `Snapshot` / `RenderTape` and pairs
its `DrawChar` glyphs (`shape_id`, `scale`, `(u, v)`) with TeX's, nearest
first, among those of the same glyph and size, and its `FillRect` rules
with TeX's. A formula matches if the box, every glyph, and every rule
are within 0.002 em of TeX's (TeX computes in `2^-16 pt`, while
Composition IR computes in `Q16.16` `EmUnit` = `2^-16 em`, rounding font
design units slightly differently) and neither has an item the other
lacks. The formulas that do not match must be exactly those of
`crates/formula-core/testdata/layout/differences.tsv` (29), with how far off they are,
rounded to 0.001 em, and why; after a layout change,
`FORMULA_CORE_UPDATE_LAYOUT=1` rewrites it, keeping the reasons
(`FORMULA_CORE_LAYOUT_SHOW=id,...` prints both layouts). The reasons:

| Reason | Why formula-core's layout differs from XeTeX's |
| --- | --- |
| `operator-font` | unicode-math sets operator names letter by letter in the math font, each with its italic correction; formula-core sets the name as one word, as LaTeX's `\operator@font` does. |
| `bold-font` | unicode-math has no bold math font (`\boldsymbol` falls back to the regular one); formula-core uses the bold letters. |
| `xetex-gap-font` | XeTeX's `make_fraction` and `make_radical` take the gap's constants from `cur_f`, the font of the last character fetched, so a fraction whose parts end in a script gets the script's gaps; formula-core uses the fraction's own style's. |
| `rule-gap` | `\above`'s gaps: XeTeX's OpenType fraction gaps; formula-core's 3θ and θ (the TeXbook, rule 15d). |
| `fraction-delimiters` | `\choose`'s delimiters: XeTeX's `delim1` from the OpenType font; formula-core's cmsy's 2.39. |
| `assembly` | A delimiter or arrow built from parts: XeTeX overlaps the parts by its own rule. |
| `brace` | `\overbrace` and `\underbrace`: unicode-math's OpenType wide accent; formula-core's amsmath one. |
| `xarrow` | `\xrightarrow` and `\xleftarrow`: amsmath's arrow is a `−` and a `→`; formula-core's one stretched arrow. |
| `rules` | Array rules and `\boxed`'s frame: the same ink, cut into other rules. |
| `rlap` | LaTeX's `\rlap` takes text; MathJax's (and formula-core's) math. |
| `bigcirc` | unicode-math's `\bigcirc` is U+25CB; formula-core's TeX's large circle, U+25EF. |
| `sideset` | amsmath's `\sideset` puts an empty Ord box before its `\mathop`, with the spacing of an Ord; formula-core does not yet. |
| `smallmatrix` | formula-core's columns are MathJax's, 0.333em of the script size apart; amsmath's `\thickspace` puts TeX's 0.083 em farther apart. |
| `substack` | Not yet known: TeX's lines are 0.588 em apart, formula-core's 0.7 (subarray's `\baselineskip` is fontdimen 10 + 12 of the script font). |
| `open` | Not yet known: 0.012 em in the width of `\oint_\gamma`'s script. |

## Features from amsmath

`amsmath`'s user commands that MathJax 4.1.3 does not have, found by
comparing `amsmath.dtx`'s definitions with MathJax's `ams` package. They are
provided by the `ams` package (`semantic/pkg_catalog.rs`, `semantic/commands.rs`,
and `semantic/env_grid.rs`), taking precedence over MathJax's base definitions
for commands that `amsmath.dtx` defines differently (see the departures above).

| Command | amsmath's definition | formula-core |
| --- | --- | --- |
| `\medspace`, `\thickspace` | `\let\medspace\:`, `\let\thickspace\;` | As `\:` and `\;` |
| `\Hat`, `\Check`, `\Tilde`, `\Acute`, `\Grave`, `\Dot`, `\Ddot`, `\Breve`, `\Bar`, `\Vec` | `\def\Hat{\hat}` and so on | Macros, as amsmath's |
| `\DOTSB`, `\DOTSI`, `\DOTSX` | `\let\DOTSB\relax` and so on: marks for `\dots`, which picks `\dotsb`, `\dotsi`, or `\dotso` and the `\,` of its `\extra@`, when the command after it is a macro whose definition starts with one (`\mdots@@`, `\DOTS@`) | The marks do nothing. `\dots` finds them at the start of the user's macros (`\newcommand`, `\def`) and in the commands amsmath defines with them: `\coprod`, `\bigvee`, `\bigwedge`, `\biguplus`, `\bigcap`, `\bigcup`, `\prod`, `\sum`, `\bigotimes`, `\bigoplus`, `\bigodot`, `\bigsqcup`, `\implies`, `\impliedby`, `\And`, the long arrows, `\mapsto`, `\longmapsto`, `\hookrightarrow`, `\hookleftarrow`, `\iff`, `\doteq`, `\xrightarrow`, `\xleftarrow` (`\DOTSB`) and `\int`, `\oint`, `\iint`, `\iiint`, `\iiiint`, `\idotsint` (`\DOTSI`). As in amsmath, a mark right after `\dots` is `\relax`, not a macro, and decides nothing. Without a mark, `\dots` is MathJax's (centered before a binary operator or a relation, low otherwise); amsmath's other tests (a comma, `\not`, `\boldsymbol`, the `\,` before a closing delimiter) are not carried over. |
| `\hdotsfor[spread]{n}` | `\multicolumn{n}c{\mkern-a\xleaders\hbox{$\mkern a.\mkern a$}\hfill\mkern-a}`, `a` being `spread` times `\dotsspace@` (1.5mu) | A cell spanning `n` columns (`SemanticKind::DotsFor`; the columns after the first are empty cells of the row, and the next `&` comes after them), the dots drawn as `\xleaders` draws them: as many boxes as fit, the space left over shared before, between and after them. What follows `\hdotsfor` in the cell comes after the dots. As `\multicolumn`, it must start a cell of an array or alignment ("Misplaced \hdotsfor", TeX's "Misplaced \omit"; as `\multicolumn`, it leaves out the column's template: its `>{...}` and `<{...}`, its paragraph (`p`, `m`, `b`), its fixed width and its rules; `n` counts the preamble's columns, the `@{...}` and `!{...}` material between and after them, part of the template of the column before it in array.sty, being spanned with them); `n` is a positive integer and `spread` a number ("Invalid number"; TeX's `\multispan` takes 0 as 1); `n` past an alignment's columns is TeX's "Extra alignment tab" (eqnarray, plain TeX's macros) or amsmath's "Extra & on this line" (`alignat`); `n` above `maxBuffer` is the buffer error, as many `&`s would be. |
| `\intertext{text}` | In `align`, `gather` and their relatives (`\intertext@`): `\noalign{\vskip\belowdisplayskip\vbox{\noindent text\par}\vskip\abovedisplayskip}`, after a `\\` if the row has not ended; elsewhere "Invalid use of \intertext" | A row of its own (`TableSpec::intertexts`) with the text, which takes no part in the columns' widths, so the rows on either side keep one alignment; it is not numbered. 10pt (the skips' natural size) above and below it. The text is set at the alignment's left edge on one line, and its width takes no part in the alignment's (so a long text moves, shrinks or retags no row; it sticks out to the right, in the ink bounds): amsmath sets it as a paragraph from the display's left margin, which is the alignment's left edge when no display width is given. Elsewhere (`aligned`, `split`, `multline`, `eqnarray`, a group in a cell), amsmath's error. |
| `\displaybreak[n]`, `\allowdisplaybreaks[n]` | Page breaks in a display (`\dspbrk@`, `\getdsp@pen`) | A formula has no pages: they read their argument (an integer, from 0 to 4 for `\allowdisplaybreaks`, whose `\ifcase` gives no penalty otherwise: "Invalid number") and do nothing, wherever they are (amsmath rejects `\displaybreak` outside a display's alignment and in `aligned` and friends) |
| `\raisetag{dimen}` | `\raise@tag`: the equation's tag moves up by `dimen` when amsmath has to set it on a line of its own; in its normal place it does not move | The row's (or display's) tag (`RowTagSpec::raise`) moves up by `dimen` (down if negative) when it is on a line of its own, left or right; the room left for it does not change. A bad dimension is "Missing dimension or its units for \raisetag". |

Not included: `\numberwithin` and the `subequations` environment, which
number a document's equations rather than lay out a formula (a host can
number formulas as it wishes); `\nobreakdash`, which is for text; and
amsmath's internal lengths (`\minalignsep`, `\mintagsep`), which are
used as amsmath uses them. Commands that are in neither MathJax nor
amsmath, such as TeX's `\penalty`, are not in formula-core.

## Fixes to the parser this replaces

The parser formula-core had before followed TeX by hand (`src/parser.rs`,
removed after commit `021f06a`). Where its output differed from the unified
Stage-1 / Stage-2 TeX pipeline's, `formula-core` follows TeX, LaTeX, and
MathJax as follows.

| Input | Before | Now | Source |
| --- | --- | --- | --- |
| `x'`, `x'^2`, `x''_1` | The prime is an atom of its own (an apostrophe), and the script goes on it | `x^{\prime}`, `x^{\prime 2}`, `x^{\prime\prime}_1` | The TeXbook, appendix B (`\pr@m@s`): `'` is `^\bgroup\prime`, and primes and a following superscript are one superscript. |
| `\operatorname{arg\,max}`, `\operatorname{a+}` | The name as typed, commands and all | The name parsed as upright math | amsmath.dtx: `\operatorname`'s argument is math in `\operator@font`. |
| `\sideset{}{'}\sum` | The prime lost | The prime after the sum | The TeXbook, appendix B: `'` is `^{\prime}`. |
| `\text{\U{65}}`, `\mbox{a \(b\) c}` | `\U` and `\(...\)` kept as text | The character, and in-line math | MathJax's `internalMath`. |
| `\TeX`, `\LaTeX` | Upright letters | MathJax's definitions: math letters, as LaTeX's `\TeX` gives in math | LaTeX's `\TeX` is `T\kern-.1667em\lower.5ex\hbox{E}\kern-.125emX`: in math its T and X are math letters. |
| `x_\begin{matrix}a\end{matrix}`, `x^\pmod n` | Accepted, the expansion as the script | Error: "Missing open brace for subscript" (as MathJax) | The TeXbook, chapter 17: a script is a math field, a character or a group; what a macro expands to after `^` must start with one. |
| `\begin{empheq}[left={L}{R}]{align}`, a key's value of groups side by side | The value `L}{R`: the braces the value starts with are taken away though they close before its end (`readValue` lowers its count of them only at a character) | `{L}{R}`: only braces around the whole value are taken away | keyval.sty: `\KV@@sp@def` strips one pair of braces around the whole value. |
| `\mathtoolsset{multlined-pos={}}` | Error: "Value for key 'multlined-pos' is not of the expected type" | The default position, as MathJax takes it | MathJax's `keyvalOptions`: the key's default is a string, which `{}` is. |
| `\shoveleft[1em]{+ g}` in `multlined` | `+` a binary operator | `+` unary, the first atom of its line | mathtools.dtx: `\shoveleft[#1]#2` is `\hfilneg\kern#1 #2`; a kern is not an atom. |
| `\begin{array}{{c{c}}c}` | Three columns | Error: "Illegal pream-token (c{c})" (as MathJax) | LaTeX's `\@mkpream`: a group is one preamble token. |
| `\rule{2cm}{1cm}`, `\hspace{3mm}` | `cm` and `mm` rounded (2.845em, .2845em) | 72.27pt to the inch over 2.54 (2.84528em) | The TeXbook, chapter 10. |
| `\skew7\hat A`, `\Big{\{}`, `a\$b`, `A \` and a no-break space | Errors | Accepted | Macro arguments are single tokens or groups (`\skew#1#2#3`, amsmath's `\Big#1`); `\$` and a control space before any character are TeX's. |

