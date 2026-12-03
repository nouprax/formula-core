# formula-core

A platform-independent formula engine written in Rust, for math, physics and
chemistry notation. It parses LaTeX (both one-shot MathJax-compatible documents
and live incremental `Session` edits), lays it out in fixed-point `EmUnit`
(`Q16.16` em) with TeX rules driven by an OpenType `MATH` font, and emits an
immutable **Composition IR** (`Frame` / `Snapshot` / `RenderTape` + `FCTP` &
`FCGO` wire buffers). Each platform only paints that tape with its native
graphics stack, so layout is bit-identical everywhere and nothing runs in
JavaScript.

```
LaTeX ──► CST ──► Semantic IR ──► Frame / Snapshot ──► RenderTape (IR) ──► platform renderer
                                        ▲                                    ├─ iOS/macOS  CoreText + CoreGraphics
                              OpenType MATH font                             ├─ Android    Canvas / Skia
                              (parsed in the core)                           ├─ Windows    DirectWrite + Direct2D
                                                                             └─ Web        WASM + Canvas2D / SVG
```

## Crates

| Crate | Purpose | Consumers |
|---|---|---|
| `crates/formula-core` | Parser, layout, IR, debug SVG | everything |
| `crates/formula-core-ffi` | Stable C ABI + `include/formula_core.h`; C# declarations generated from it (feature `csharp`) | Windows (C++, C#), any C/C++ host |
| `crates/formula-core-uniffi` | Generated Swift and Kotlin APIs | iOS, macOS, Android |
| `crates/formula-core-wasm` | `wasm-bindgen` entry points | Web |

The default font is **New Computer Modern Math** (the Computer Modern look of
LaTeX, extended to all of MathJax's symbols), bundled in
[`fonts/new-computer-modern-math`](fonts/new-computer-modern-math). Each
binding exposes its bytes (C: `fc_bundled_font_data`, others: `font()`) so renderers draw from the
same font the layout used.

Platform integration notes live in [`platforms/`](platforms); the IR contract is
specified in [`docs/ir.md`](docs/ir.md).

## Quick start

```bash
cargo test --workspace
```

Usage examples live in the end-to-end tests,
[`crates/formula-core/tests/render.rs`](crates/formula-core/tests/render.rs). Each
case renders a formula through the public API and compares it with an SVG
snapshot in [`crates/formula-core/tests/snapshots/`](crates/formula-core/tests/snapshots),
so the snapshots double as a gallery. After an intentional layout change,
review the diff and regenerate them:

```bash
FORMULA_CORE_UPDATE_SNAPSHOTS=1 cargo test -p formula-core --test render
```

```bash
scripts/gen-bindings.sh
```

### Fuzzing

The fuzz targets (`fuzz/`: `render_latex`, `render_latex_recover`,
`render_document`, `mhchem`) need nightly Rust and `cargo install
cargo-fuzz`. Seed them with MathJax's testsuite and mhchem's cases, then
run one:

```bash
python3 scripts/fuzz/corpus.py
cd fuzz && cargo +nightly fuzz run -O render_latex -- -dict=tex.dict -max_len=2048 -timeout=20 -rss_limit_mb=3072
```

A failing input is saved under `fuzz/artifacts/<target>/`; each one fixed
becomes a test, with the other bounds on what a formula may take, in
[`crates/formula-core/tests/stress.rs`](crates/formula-core/tests/stress.rs).

### Benchmarks

[`crates/formula-core/benches/render.rs`](crates/formula-core/benches/render.rs)
counts the instructions the public entry points execute, in Callgrind
(with gungraun): setup, common formulas, long ones at growing lengths,
mhchem, a document, line breaking and SVG. It needs Valgrind and
gungraun's runner. To compare a change with `main`:

```bash
cargo install gungraun-runner --version 0.18.2 --locked
git switch main && cargo bench -p formula-core --bench render -- --save-baseline=base
git switch -  && cargo bench -p formula-core --bench render -- --baseline=base --callgrind-limits='ir=1%'
```

CI does the same on each pull request and fails where a benchmark's
count grew by more than 1%.

### Checking the layout against TeX

[`crates/formula-core/tests/layout.rs`](crates/formula-core/tests/layout.rs)
compares the layout of the formulas in `testdata/layout/formulas.tsv` with
XeTeX's, in the same font file, and requires the formulas that differ to
be those listed, with why, in `testdata/layout/differences.tsv`. After
adding formulas, rerun XeTeX (it needs xelatex with unicode-math and lm,
and Python's fontTools); after a layout change, regenerate the list and
review it:

```bash
python3 scripts/layout/tex.py
FORMULA_CORE_UPDATE_LAYOUT=1 cargo test -p formula-core --test layout
```

## Status

Early. Working end to end:

- LaTeX: `^`, `_`, `\frac`, `\sqrt`, spacing commands
- The symbol set of MathJax 4's base and AMS packages (Greek and Hebrew
  letters, binary operators, relations, arrows, negated relations,
  delimiters, `\not`, `\dots`), generated from MathJax's tables by
  `scripts/gen-symbols.py`. Atom classes come from LaTeX, amssymb and plain
  TeX where they define the command, so spacing follows TeX. The bundled
  font has a glyph for every one.
- Math alphabets: `\mathrm`, `\mathit`, `\mathbf`, `\mathbfit`, `\mathbb`,
  `\mathcal`, `\mathscr`, `\mathfrak`, `\mathsf`, `\mathtt` and their
  bold / `\sym...` forms, `\Bbb`, `\frak`, `\boldsymbol`, and the switches
  `\rm`, `\bf`, `\it`, `\cal`, `\sf`, `\tt`. As in TeX they change letters,
  digits and capital Greek; only `\boldsymbol` makes lowercase Greek bold.
- amsmath and plain TeX constructions, as amsmath and plain TeX define them:
  `\xrightarrow` / `\xleftarrow` (`\ext@arrow`), `\cfrac[l|r]`, `\over`,
  `\atop`, `\above`, `\choose`, `\brack`, `\brace` and the `withdelims`
  forms, `\buildrel`, `\overunderset`, `\stackbin`, `\sideset`, `\substack`,
  `\idotsint`, `\overparen` / `\underparen`, `\underrightarrow` and friends,
  `\varliminf` / `\varlimsup` / `\varinjlim` / `\varprojlim`, `\bmod`,
  `\pmod`, `\pod`, `\mod`, `\boxed`, `\fbox`, `\framebox`, `\makebox`,
  `\root ... \of`, `\uproot` / `\leftroot` (in mu), `\hspace`, `\hskip`,
  `\kern`, `\mskip`, `\mkern`, `\mspace` and the named spaces (as in TeX,
  em and ex are the text font's, so `\quad` is as wide in a script; mu
  follow the script style; pt and the like are fixed), `\raise`,
  `\lower`, `\moveleft`, `\moveright`, `\llap`, `\rlap`, `\vbox`, `\vtop`,
  `\vcenter`, `\mathchoice`, `\nonscript`, `\rule`, `\Rule`, `\Space`,
  `\skew`, `\pmb`, `\TeX`, `\LaTeX`; font sizes `\tiny` ... `\Huge`
  (LaTeX's sizes) and MathJax's `\Tiny`, `\SMALL`, `\Small`, `\HUGE`
- Text: `\text`, `\mbox`, `\textrm`, `\textit`, `\textbf`, `\textsf`,
  `\texttt`, with `$...$` math inside; `\mathop`, `\mathbin`, `\mathrel`,
  `\mathord`, `\mathopen`, `\mathclose`, `\mathpunct`, `\mathinner`;
  `\iff`, `\implies`, `\impliedby`
- Delimiters: `\left ... \middle ... \right` (including `\left.`)
  stretched with the font's size variants and glyph assembly, and `\big`,
  `\Big`, `\bigg`, `\Bigg` with `l` / `r` / `m` suffixes
- Environments: `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`,
  `Vmatrix`, `smallmatrix`, `cases`, `aligned`, `alignedat`, `gathered`
  (with `[t]` / `[b]`), `split`, `array`, `darray` and `subarray`, with
  `\\[<dimen>]` or `\cr` row ends, `\hline` / `\hdashline` and `|` / `:`
  column rules (LaTeX's and arydshln's), array.sty's preamble (`p` / `m`
  / `b` paragraph columns, `w` / `W` fixed widths, `@{...}`, `!{...}`,
  `>{...}`, `<{...}`, `*{n}{...}`, `\newcolumntype`, lasting to the end of a
  `render_document`) and MathJax's `P` /
  `M` / `B` math paragraph columns and `\breakAlign` (checked; cells are not
  broken, as in TeX), and LaTeX's `math`; plain TeX's
  `\matrix` (and MathJax's `\array`), `\pmatrix`, `\cases` (text in the
  second column), `\eqalign` and `\displaylines`, rows spaced by TeX's
  `\baselineskip` and `\lineskip`
- Large operators (`\sum`, `\prod`, `\int`, `\oint`, `\bigcup`, ...) with
  display-size variants, limits above and below in display style, and
  `\limits` / `\nolimits`
- Text paragraphs: `\parbox[t|c|b]{width}{...}`, justified with TeX's
  paragraph algorithm (`$...$` math breaks where in-line math breaks)
- Operator names (`\lim`, `\max`, `\sin`, `\log`, ...),
  `\operatorname` / `\operatorname*` and `\DeclareMathOperator` /
  `\DeclareMathOperator*` (lasting to the end of a `render_document`)
- The full TeX inter-atom spacing table
- TeXbook Appendix G details: cramped styles (radicands, denominators and
  subscripts raise superscripts less), italic correction after bare
  characters (rule 17), superscript/subscript adjustment (rule 18e),
  `\bigopspacing5` around limits, and `\displaystyle` / `\textstyle` /
  `\scriptstyle` / `\scriptscriptstyle`
- Script sizes as in TeX: script and scriptscript styles use the font's
  optical script designs (OpenType `ssty`, the equivalents of cmmi7 /
  cmmi5), and scripts are kerned into the base's corners with the font's
  cut-in kerns (OpenType `MathKernInfo`, applied as XeTeX does: `F_n` tucks
  the subscript under the F)
- Accents (`\hat`, `\bar`, `\vec`, `\dot`, `\tilde`, ...) placed at the font's
  attachment points (rule 12), wide accents (`\widehat`, `\widetilde`) and
  stretchy arrows (`\overrightarrow`, ...), `\overline` / `\underline`
  (rules 9, 10), `\overbrace` / `\underbrace` with labels, `\overset` /
  `\underset` / `\stackrel`, `\sqrt[n]{x}`, and `\binom`, `\dfrac`,
  `\tfrac`, `\genfrac` (rule 15)
- Line breaking following The TeXbook, with MathJax 4's feature set:
  displayed formulas wider than `max_width` break before relations and
  operators with TeX's paragraph algorithm (chapter 19 layout), or scale to
  fit; in-line formulas are cut into segments at TeX's break points for the
  host's text engine; `\\`, `\allowbreak`, `\nobreak`, `\goodbreak`,
  `\badbreak`, plain TeX's discretionary `\*`, MathJax's
  `indentalign` environment and `\hsize` for multi-line `\vbox` / `\vtop` /
  `\vcenter`. See [`docs/ir.md`](docs/ir.md#line-breaking).
- Equation numbers with MathJax 4's commands, placed as TeX places
  `\eqno` / `\leqno`: `equation`, `displaymath`, `align`, `alignat`,
  `xalignat`, `xxalignat`, `flalign`, `eqnarray`, `gather`, `multline`
  (and starred, with `\shoveleft` / `\shoveright`), plain TeX's
  `\eqalignno` / `\leqalignno`, `\tag`, `\tag*`, `\notag`, `\nonumber`,
  `\label`, `\ref`, `\eqref`; alignments spread across the display width
  as amsmath spreads them; numbering modes none / ams / all, numbers on
  either side, and numbering and references across a document. See
  [`docs/ir.md`](docs/ir.md#equation-numbers).
- Height adjustments: `\phantom`, `\hphantom`, `\vphantom`, `\mathstrut`,
  `\strut` and `\smash` / `\smash[t]` / `\smash[b]`. As in TeX, radicals,
  overlines and accents follow their own content (`\sqrt{a} + \sqrt{d} +
  \sqrt{y}` differ); these commands align them.
- Color, from MathJax's `color`, `colortbl` and `bbox` extensions:
  `\color` (to the end of its group, as in LaTeX), `\textcolor`,
  `\definecolor` (lasting to the end of a `render_document`), `\colorbox`,
  `\fcolorbox` (with LaTeX's `\fboxsep` and `\fboxrule`), with MathJax's
  dvips names, CSS names and hex values and the `rgb`, `RGB` and `gray`
  models; `\cellcolor`, `\rowcolor`, `\columncolor` in arrays, matrices
  and `cases` (MathJax's array items); and
  `\bbox[padding,color,style]` with CSS borders. Items carry an optional
  color in the IR. See [`docs/ir.md`](docs/ir.md#items).
- Strike-outs and enclosures, from MathJax's `cancel` and `enclose`
  extensions: `\cancel`, `\bcancel`, `\xcancel` and `\cancelto` drawn as
  LaTeX's cancel.sty draws them (slope and length from the box's shape,
  the value a style smaller at the arrow's head), and `\enclose` with all
  of MathJax's notations (box, rounded box, circle, sides, strikes,
  arrows, `longdiv`, `phasorangle`, `radical`, ...) and attributes
  (`mathcolor`, `mathbackground`, `data-padding`, `data-thickness`,
  `data-arrowhead`). Stroked lines reach the IR as filled outlines (`Path`
  items), so renderers only fill.
- More of MathJax's extensions: `upgreek` (`\upalpha` ... `\Upomega`,
  upright) and `gensymb` (`\degree`, `\celsius`, `\ohm`, `\micro`,
  `\perthousand`); `extpfeil` (`\xtwoheadrightarrow`,
  `\xtwoheadleftarrow`, `\xmapsto`, `\xlongequal`, `\xtofrom` with
  extpfeil.sty's spacing, and MathJax's `\Newextarrow`); `centernot`
  (`\centernot`, MathJax's `\centerOver`); and `braket` (`\bra`, `\ket`,
  `\braket`, `\set` and the stretchy `\Bra`, `\Ket`, `\Braket`, `\Set`,
  as braket.sty expands them, with MathJax's `\ketbra` and `\Ketbra`).
- Packages loaded on request (`RenderOptions::packages` or `\require`):
  `bbm` (`\mathbbm`, `\mathbbmss`, `\mathbbmtt`, `\mathversion`), `dsfont`
  (`\mathds`) and `bboldx` (`\mathbb`, `\mathbfbb`, `\textbb`, its Greek
  letters and delimiters), in Unicode's double-struck letters; `units`
  (`\unit`, also as MathJax's `\units`, `\unitfrac`, and `\nicefrac` as
  nicefrac.sty sets it); `fontsizev3`; `amscd` (the `CD` environment's
  commutative diagrams, `@>>>`, `@VVV`, `@=` and the others, with
  `\minCDarrowwidth` and MathJax's `\minCDarrowheight`, as amscd.sty draws
  them); `cases` (cases.sty's `numcases` and `subnumcases`, each row
  numbered, `1a`, `1b`, ... for `subnumcases`); `empheq` (the `empheq`
  environment, with `left` and `right` material beside `equation`,
  `align`, `gather`, `flalign`, `alignat` or `multline`, and its
  delimiters `\empheqlbrace`, `\empheql<delim>`, ... as tall as the
  display); `begingroup` (`\begingroup`, `\endgroup`, `\global`,
  `\gdef`, `\begingroupReset` and `\begingroupSandbox`, the groups lasting
  from formula to formula); `tagformat` (loaded by the
  host: equation numbers, tags and `\eqref` from templates in its options,
  `number = "A{n}"`, `tag = "[{tag}]"`, `ref = "**{tag}**"`); and
  `setoptions` (`\setOptions[package]{key=value}` and
  `\require[options]{package}`, lasting for the formulas after it, with
  MathJax's policy, `allowPackageDefault`, `allowOptionsDefault` and
  `allowOptions.<package>[.<option>]`, in its options; the jax's bounds
  may not be raised, and an option the layout does not read is an error);
  and `noerrors`, with which `render_latex_recover` (C:
  `fc_render_latex_recover`; Swift, Kotlin and WASM: `Renderer.recover`)
  and `render_document` show a formula with an error
  as its source, red on yellow as MathJax shows it, and return the error
  with it.
- MathJax's `html` package (which autoload loads when one of its commands
  is used), rendered without HTML: `\href`, `\class`, `\cssId` and
  `\data` typeset their body and drop the attribute; `\style` draws its
  `color`, `background` and border on the node it styles (which keeps its
  class, scripts and limits) and drops the rest of the CSS. And
  `action`, also autoloaded, rendered statically: `\toggle` shows its
  first state, `\mathtip` and `\texttip` their math without the tip. `texhtml` loads with `allowTexHTML` off,
  as MathJax ships it, and cannot be turned on: formula-core has no HTML
  layout.
- mhchem (`\ce`, `\pu`), loaded on request or by autoload at its first
  command: mhchemParser 4.2.1, the library MathJax's mhchem uses, translated
  to Rust and checked against it (formulae, charges, isotopes, reaction
  arrows with labels, bonds, states of aggregation, physical units),
  with MathJax's mhchem arrows and bonds drawn from the math font's
  arrows and from rules.
- bussproofs' proof trees (`prooftree`, `\AxiomC`, `\UnaryInfC` ...
  `\QuinaryInfC`, `\Axiom$...\fCenter...$` and the `Inf` forms,
  `\LeftLabel`, `\RightLabel`, `\noLine`, `\dashedLine`, `\dottedLine`,
  `\doubleLine` and their `\always` forms, `\rootAtTop`), laid out as
  bussproofs.sty lays them out.
- mathtools' commands, as mathtools.dtx defines them: its extensible
  arrows (`\xleftrightarrow`, `\xLeftarrow`, `\xhookrightarrow`, the
  harpoons and harpoon pairs, `\xlongrightarrow`, ...), `\mathllap`,
  `\mathrlap`, `\mathclap` and their cramped forms, `\clap` and the text
  laps, `\cramped`, `\mathmbox`, `\mathmakebox`, the colon relations
  (`\vcentcolon`, `\coloneqq`, `\Coloneqq`, `\eqqcolon`, `\dblcolon`,
  ...), `\overbracket`, `\underbracket`, `\splitfrac`, `\splitdfrac`,
  `\bigtimes`, `\xmathstrut`, `\nuparrow`, `\ndownarrow`, `\lparen`,
  `\rparen` and `\refeq`.
- mathtools' environments: `matrix*` and its fenced forms with a column
  alignment, `smallmatrix*`, `psmallmatrix` and the other fenced small
  matrices, `dcases`, `rcases`, `drcases` and their starred forms with a
  text column, `cases*`, `lgathered`, `rgathered`, `multlined` (with
  `\shoveleft[dimen]` and `\shoveright[dimen]`), `crampedsubarray` and
  `\crampedsubstack`, and `\vdotswithin`.
- mathtools' `\DeclarePairedDelimiter`, `\DeclarePairedDelimiterX` and
  `\DeclarePairedDelimiterXPP` (lasting beyond the formula, with the star,
  size and `\delimsize` of mathtools' wrappers, expanded into the input as
  MathJax's macros are, so an `&` or `\tag` in one acts as written there),
  `\prescript`,
  `\adjustlimits`, and the tag forms `\newtagform`, `\renewtagform` and
  `\usetagform`, which number equations and `\eqref` in their form.
- mathtools' commands for alignment rows: `\MoveEqLeft`, `\Aboxed` and
  `\MakeAboxedCommand` (with MathJax's starred form for a box of math),
  `\ArrowBetweenLines`, `\shortvdotswithin`, `\MTFlushSpaceAbove` and
  `\MTFlushSpaceBelow`, and the `spreadlines` environment (`\jot`).
- `\mathtoolsset` with MathJax's mathtools options, lasting beyond the
  formula as MathJax's do: `multlined-pos`, `multlined-width`,
  `firstline-afterskip`, `lastline-preskip` and MathJax's `multlined-gap`,
  `smallmatrix-align`, `shortvdotsadjustabove`, `shortvdotsadjustbelow`,
  `centercolon` (`:` is `\vcentcolon`, MathJax's `\vcentercolon`),
  `legacycolonsymbols`, the `prescript-sup-format`, `-sub-` and `-arg-`
  formats, and MathJax's `use-unicode` (`≔` for `\coloneqq`, `⩴` for `\Coloneqq` and `\Coloneq`, ...).
  MathJax's `centercolon-offset`, `thincolon-dx` and `thincolon-dw`, which
  tune its approximation of the centered colon, are accepted and change
  nothing: the colon here is mathtools' own, centered on the axis.
- Packages loaded only when asked for, as MathJax 4 loads them: by the
  host (`RenderOptions::packages`, MathJax's `packages`, with each
  package's options in `RenderOptions::package_options`, as MathJax's
  configuration block named after it) or by the formula
  with MathJax's `\require{package}`, which lasts for the formulas after
  it. Loaded by the host, a package's commands replace those of the same
  name; required, it comes after the packages loaded so far and keeps what
  they define (braket, which MathJax loads when one of its commands is first
  used, keeps its commands if it came first), as in MathJax.
- physics (physics.sty, MathJax's `physics`), so loaded: automatic bracing
  (`\qty`, `\pqty`, `\abs`, `\norm`, `\eval`, `\order`, `\comm`,
  `\acomm`, `\pb`), vector notation (`\vb`, `\va`, `\vu`, `\vdot`,
  `\cross`, `\grad`, `\div`, `\curl`, `\laplacian`), operators with
  automatic parentheses (`\sin(x)`, `\exp`, `\det`, `\tr`, `\Re`, ...) and
  quick quad text (`\qq`, `\qc`, `\qif`, ...), as physics.sty defines them.
- Layout from the font's `MATH` table, outline-based SVG output, and all four
  bindings

Next steps, roughly in order:

1. The rest of MathJax's extensions (`html`, `tagformat`, `setoptions`, ...).
2. Physics notation (`siunitx` units).
3. Platform renderers and accessibility.

## License

The code is licensed under the [MIT License](LICENSE). The bundled New
Computer Modern Math font is distributed unmodified under the GUST Font
License; see
[`fonts/new-computer-modern-math/GUST-FONT-LICENSE.txt`](fonts/new-computer-modern-math/GUST-FONT-LICENSE.txt).

The symbol tables in `crates/formula-core/src/symbol_table.rs` are generated
from [MathJax](https://github.com/mathjax/MathJax-src) (Apache License 2.0)
and from the class definitions of LaTeX, the AMS fonts packages and plain
TeX; see `scripts/gen-symbols.py`.
