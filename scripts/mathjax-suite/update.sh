#!/usr/bin/env bash
# Regenerates crates/formula-core/testdata/mathjax-suite/suite.tsv: the
# inputs of MathJax 4.1.3's TeX testsuite whose packages formula-core has,
# each with the result MathJax gives for it. Needs git, node, npm and
# python3; works in scripts/mathjax-suite/work (ignored by git).
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work="$here/work"
version=4.1.3
mkdir -p "$work"

# The testsuite's TeX tests.
if [ ! -d "$work/MathJax-src" ]; then
    git clone --quiet --depth 1 --branch "$version" --filter=blob:none --sparse \
        https://github.com/mathjax/MathJax-src.git "$work/MathJax-src"
    git -C "$work/MathJax-src" sparse-checkout set testsuite/tests/input/tex
fi

# MathJax itself, at the same version (package.json pins it).
(cd "$here" && npm install --silent --no-audit --no-fund)

# 1. Every input the tests give the TeX input jax, with its packages.
node "$here/run.mjs" "$work/MathJax-src/testsuite/tests/input/tex" "$work/records.jsonl"

# 2. Those whose packages formula-core has (the packages it registers).
packages=$(grep -ho 'name: "[a-z0-9]*",' "$root"/crates/formula-core/src/semantic/mjx/*/configuration.rs \
    | sed 's/name: "\(.*\)",/\1/' | sort -u | paste -sd, -)
# And the testsuite's own `retry` package (Begingroup.test.ts), which
# formula-core's tests define as the testsuite does (see truth.mjs).
packages="$packages,retry"
python3 "$here/select.py" "$work/records.jsonl" "$packages" "$work/selected.tsv"

# 3. MathJax's result for each.
out="$root/crates/formula-core/testdata/mathjax-suite"
mkdir -p "$out"
node "$here/truth.mjs" "$work/selected.tsv" "$out/suite.tsv"
