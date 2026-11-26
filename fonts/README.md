# Fonts

The core bundles one OpenType font with a `MATH` table and reads all layout
metrics from it, so every platform lays out identically.

| Directory | Font | Version | License |
|---|---|---|---|
| `latin-modern-math/` | Latin Modern Math | 1.959 (2014-09-05), from CTAN `fonts/lm-math` | GUST Font License (LPPL 1.3c instance) |

The font file is distributed **unmodified**, together with its license,
README and manifest, as the GUST Font License asks. If we ever subset or
otherwise modify it, the license requests that the font and its files be
renamed.

The `bundled-font` Cargo feature (on by default) embeds it via
`include_bytes!`. Any other OpenType math font can be used at runtime through
`OpenTypeMathFont::from_bytes`, for example STIX Two Math or Libertinus Math
(both SIL OFL 1.1).
