# MathJax's TeX testsuite

`suite.tsv` holds the TeX inputs of the tests of
[MathJax 4.1.3](https://github.com/mathjax/MathJax-src/tree/4.1.3)
(`testsuite/tests/input/tex`) whose packages formula-core has, each with
the result MathJax 4.1.3 gives for it. The inputs come from MathJax's
testsuite, copyright The MathJax Consortium, under the
Apache License 2.0 (`LICENSE`, a copy of MathJax's).

Each line has six tab-separated fields:

1. the packages, comma-separated;
2. `1` for a displayed formula, `0` for an in-line one;
3. the TeX;
4. MathJax's result: `OK`, or `ERR:` and its error message (thrown, or
   in the `merror` it made);
5. the test's file and name;
6. the TeX input jax's other options, as JSON.

Backslashes, line breaks and tabs in fields 3 to 5 are escaped (`\\`,
`\n`, `\t`).

`differences.tsv` lists the records where formula-core's result differs
(test name, TeX, MathJax's result, formula-core's). The test
`tex::tests::mathjax_testsuite_differs_only_where_recorded` fails when that
list changes; `FORMULA_CORE_UPDATE_SUITE=1` writes it anew. Each record in
it is a departure recorded in
[`docs/mathjax-architecture.md`](../../../../docs/mathjax-architecture.md)
or a feature not translated yet.

`scripts/mathjax-suite/update.sh` makes `suite.tsv` again (for another
MathJax version, or once more packages are translated).
