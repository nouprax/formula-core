# The TeX input: MathJax's architecture in Rust

formula-core's TeX input is a translation of MathJax 4.1.3's TeX input
jax (`ts/input/tex`). The configuration layer and the parsing layer,
including the stack machine, are carried over one to one. The output is
different: MathJax builds MathML nodes (`MmlNode`), while formula-core
builds its own AST (`ast::Node`), with source spans for editors and
language servers. Nothing of MathML is carried over: no `MmlNode`, no
MathML serialization, no MathML filters.

Behavior follows TeX and LaTeX's sources. Where MathJax departs from them,
each case is decided on its own: either MathJax's choice is a reasonable
adaptation and is kept, or TeX's behavior is followed. Every departure
from MathJax is recorded under [Departures from MathJax](#departures-from-mathjax).

## Goal (the bar a pull request must meet)

1. **Structure.** Every class, method, stack item and token map of the
   configuration and parsing layers has a Rust counterpart. The mapping
   is listed in [Mapping](#mapping), and each Rust item's documentation
   names its MathJax original.
2. **Packages.** Each MathJax package is its own module, with MathJax's
   map names, entries, options, priorities and dependencies. `\require`
   and autoload work as MathJax's `require` and `autoload` packages do.
3. **Behavior.** Checked without MathML:
   - On the inputs of MathJax's TeX testsuite
     (`testsuite/tests/input/tex`, 2949 inputs), formula-core accepts
     what MathJax accepts and rejects what it rejects, with MathJax's
     error messages.
   - On every input of formula-core's own tests and of the testsuite, the
     new parser gives the same AST as the parser it replaces.
   - Either check may fail only for a recorded departure.
4. **Spans.** AST nodes carry the source span they come from.
5. **Departures.** Every difference from MathJax is recorded below, with
   the source that justifies it.

## Rust adaptations of MathJax's patterns

These are changes of form, not of behavior.

- **Registries are per configuration, not global.** MathJax's
  `MapHandler` and `ConfigurationHandler` are global maps that later
  registrations overwrite. In formula-core a package registers its token
  maps when it is configured, into a registry that the
  `ParserConfiguration` owns. The lookup order is the same as MathJax's.
- **Stack items are trait objects.** MathJax's stack items are classes
  that extensions add to a factory by kind. Here they implement the
  `StackItem` trait, and `StackItemFactory` maps a kind to a constructor,
  so packages can add kinds as MathJax's do.
- **Nodes are owned.** MathJax's nodes are shared and mutable, and point
  to their parents. Stack items here own their AST nodes. Where MathJax
  changes a node that was already pushed (`\limits`, primes, `\not`), the
  Rust code changes the node in place through the item that owns it.
- **The source is a mapped string.** MathJax expands macros by splicing
  their bodies into the string it parses, and it parses arguments as
  substrings in parsers of their own. Here the parsed string keeps a map
  from its positions to positions in the original input. Spliced text
  maps to the span of the macro call that produced it, so every node's
  span is a span of what the user typed.
- **Errors are values.** `TexError` is a `Result` error. Its id and its
  message, with MathJax's `%1` arguments filled in, are MathJax's.

## Mapping

| MathJax (`ts/input/tex`) | Rust (`src/tex`) |
| --- | --- |
| `Types.ts`, `HandlerTypes.ts` | `types.rs` |
| `Token.ts` | `token.rs` |
| `TokenMap.ts` | `token_map.rs` |
| `MapHandler.ts` | `map_handler.rs` |
| `Configuration.ts` | `configuration.rs` |
| `ParseOptions.ts` | `parse_options.rs` |
| `TexParser.ts` | `tex_parser.rs` |
| `Stack.ts` | `stack.rs` |
| `StackItem.ts` | `stack_item.rs` |
| `StackItemFactory.ts` | `stack_item_factory.rs` |
| `NodeFactory.ts` | `node_factory.rs` (builds `ast::Node`) |
| `ParseMethods.ts` | `parse_methods.rs` |
| `ParseUtil.ts` | `parse_util.rs` |
| `UnitUtil.ts` | `unit_util.rs` |
| `TexError.ts` | `tex_error.rs` |
| `Tags.ts` | `tags.rs` |
| `ColumnParser.ts` | `column_parser.rs` |
| `TexConstants.ts` | `tex_constants.rs` |
| `<package>/*.ts` | `<package>/` (`configuration.rs`, `mappings.rs`, `methods.rs`, `items.rs`) |

Not carried over, because they work on MathML or on a page rather than on
a formula:

| MathJax | Why |
| --- | --- |
| `NodeUtil.ts` | Accessors for `MmlNode`; the AST's own types take their place. |
| `FilterUtil.ts` | Clean-ups of the MathML tree (`cleanStretchy`, `cleanAttributes`, `combineRelations`, `cleanSubSup`, `moveLimits`, `setInherited`, `checkScriptlevel`). The AST has none of the attributes they clean up. |
| `FindTeX.ts` | Finds math in an HTML page; formula-core is given formulas. |
| `ParseOptions.nodeLists`, `addNode`, `getList` | Lists of MathML nodes for the filters above. |
| `TexParser.updateResult` and the `data-latex` attributes | MathJax's source map, in attributes; spans take its place. |

## Departures from MathJax

Each entry gives the input, what MathJax does, what formula-core does, and
the source that decides it.

| Input | MathJax | formula-core | Source |
| --- | --- | --- | --- |
| `\cfrac[c]{a}{b}` | Error: "Illegal alignment specified in \cfrac" | Centered fraction | amsmath.dtx: `\DeclareRobustCommand{\cfrac}[3][c]`; `c` is the default, and any letter other than `l` and `r` centers. |
| `a\hfill b` outside an alignment | Error: "Unsupported use of \hfill" | Accepted; the glue has nothing to fill | The TeXbook, chapter 25: `\hfill` is horizontal glue, allowed in math mode. |
| `\cellcolor` inside a group in a cell (`\frac{\cellcolor{red}a}{b}`) | Error: "Unsupported use of \cellcolor" | Colors the cell | colortbl.dtx: `\cellcolor` "can be placed anywhere in the tabular cell"; `\CT@cellc` sets the color with `\gdef`. |
| `\tiny`, `\large`, `\Large`, `\LARGE`, `\huge`, `\Huge` | 0.6, 1.095, 1.2, 1.44, 1.728, 2.074 | 0.5, 1.2, 1.44, 1.728, 2.074, 2.488 | LaTeX's `size10.clo` (5pt, 12pt, 14.4pt, 17.28pt, 20.74pt, 24.88pt at 10pt). `\Tiny`, `\SMALL`, `\Small` and `\HUGE`, which only MathJax has, keep MathJax's sizes. |
| Dimensions in `mu` (`\mkern3mu`, `\mskip`) | Converted to em when read, the same in every style | Kept in math units, smaller in script styles | The TeXbook, chapter 18: a `mu` is 1/18 of the quad of the current style's math font. |
| `x'\rm^2` (a superscript after primes that something else ended) | Nests: `(x')^2` | Error: "Double exponent: use braces to clarify" | The TeXbook, appendix B: `'` is `^{\prime}`; once it is done, `^2` is a second superscript on the same atom. (`x'^2` is `x^{\prime 2}` in both.) |
| The number of macro expansions | Counted per parser (`maxMacros` for each argument's parser) | Counted for the whole formula | A bound on the work a formula can make: per parser, nested arguments multiply it. |
| `\hskip 1em plus 1fil minus 2pt` (glue with stretch and shrink) | Reads `1em`, and sets `plus 1fil minus 2pt` as letters | Reads the whole glue; outside an alignment it is its natural width | The TeXbook, chapter 12: `plus` and `minus` are part of the glue specification. |
| `\mathrel=` and `\mathrel{=}` (a math field, one token or a group) | Parsed alike | The token itself, or an Ord atom of the group's list | The TeXbook, chapter 17: a math field is a symbol or a math list in braces, and a braced list is an Ord atom (`{=}` is not a relation). |

## Fixes to the parser this replaces

The parser formula-core had before followed TeX by hand. Where its AST
differs from the new parser's, the new one is right, as follows.

| Input | Before | Now | Source |
| --- | --- | --- | --- |
| `x'`, `x'^2`, `x''_1` | The prime is an atom of its own (an apostrophe), and the script goes on it | `x^{\prime}`, `x^{\prime 2}`, `x^{\prime\prime}_1` | The TeXbook, appendix B (`\pr@m@s`): `'` is `^\bgroup\prime`, and primes and a following superscript are one superscript. |
| `\skew7\hat A`, `\Big{\{}`, `a\$b`, `A \` and a no-break space | Errors | Accepted | Macro arguments are single tokens or groups (`\skew#1#2#3`, amsmath's `\Big#1`); `\$` and a control space before any character are TeX's. |

