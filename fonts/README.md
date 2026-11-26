# Fonts

The core bundles one OpenType font with a `MATH` table and reads all layout
metrics from it, so every platform lays out identically.

| Directory | Font | Version | License |
|---|---|---|---|
| `new-computer-modern-math/` | New Computer Modern Math, Regular (`NewCMMath-Regular.otf`) | font 4.0, from New Computer Modern 8.1.1 (2026-06-22), CTAN `fonts/newcomputermodern` | GUST Font License (LPPL 1.3c instance) |

New Computer Modern extends Computer Modern / Latin Modern with many more
mathematical glyphs: it covers every symbol of MathJax 4's base and AMS
packages, script-size alternates (`ssty`) and cut-in kerns (`MathKernInfo`).
MathJax 4's own default font is also based on it.

Its `License.txt` (here `License-NewComputerModern.txt`) says: "All fonts are
distributed under the GUST license except NewCM10-Regular, all NewCMUncial,
and all NewCM*Devanagari". The math fonts are not among the exceptions, and
the font file names the GUST Font License in its copyright notice.

The font file is distributed **unmodified**, together with its license,
README and the GUST Font License text, as that license asks. If we ever
subset or otherwise modify it, the license requests that the font and its
files be renamed.

The `bundled-font` Cargo feature (on by default) embeds it via
`include_bytes!`. Any other OpenType math font can be used at runtime through
`OpenTypeMathFont::from_bytes`, for example Latin Modern Math (GUST), STIX
Two Math or Libertinus Math (both SIL OFL 1.1).
