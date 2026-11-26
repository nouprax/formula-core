# Fonts

The core will bundle one OpenType font with a `MATH` table and read all
metrics from it, so every platform lays out identically.

Candidates (check each license before bundling):

| Font | License |
|---|---|
| Latin Modern Math | GUST Font License |
| STIX Two Math | SIL Open Font License 1.1 |
| Libertinus Math | SIL Open Font License 1.1 |

Until a font is added, the core uses `StubFont` (approximate metrics).
