"""Writes the fuzz targets' seed corpus and dictionary.

Usage: corpus.py [--dict]

The corpus (fuzz/corpus/<target>/, not committed) is the inputs of
MathJax's testsuite (testdata/mathjax-suite/suite.tsv), each with the
header (fuzz/src/lib.rs) that adds its packages and gives its display
style, for render_latex, render_latex_recover and render_document (which also
gets each test's records in order, as one document); and the inputs of
mhchemParser's cases (testdata/mhchem/cases.tsv) for mhchem. With --dict,
it also rewrites fuzz/tex.dict: every control sequence and environment
name the testsuite's inputs use, and mhchem's tokens.
"""

import hashlib
import pathlib
import re
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
TESTDATA = ROOT / "crates" / "formula-core" / "testdata"
FUZZ = ROOT / "fuzz"


def packages():
    """The PACKAGES list of fuzz/src/lib.rs, in its order."""
    text = (FUZZ / "src" / "lib.rs").read_text()
    block = re.search(r"PACKAGES: \[&str; \d+\] = \[(.*?)\];", text, re.S)
    return re.findall(r'"([^"]+)"', block.group(1))


def unescape(s):
    """The escapes of the testdata files: \\\\, \\t, \\n."""
    return re.sub(r"\\(.)", lambda m: {"t": "\t", "n": "\n"}.get(m.group(1), m.group(1)), s)


def write(target, data):
    out = FUZZ / "corpus" / target
    out.mkdir(parents=True, exist_ok=True)
    (out / hashlib.sha1(data).hexdigest()).write_bytes(data)


def main():
    names = packages()
    suite = []
    tests = {}
    for line in (TESTDATA / "mathjax-suite" / "suite.tsv").read_bytes().decode().split("\n"):
        if not line:
            continue
        pkgs, display, tex, _, test = line.split("\t")[:5]
        mask = 0
        for p in pkgs.split(","):
            if p in names:
                mask |= 1 << names.index(p)
        style = 0 if display == "1" else 1
        header = bytes([style, 0]) + struct.pack("<I", mask)
        tex = unescape(tex)
        suite.append(tex)
        for target in ("render_latex", "render_latex_recover", "render_document"):
            write(target, header + tex.encode())
        tests.setdefault((test, header), []).append(tex)
    # A test's records in order, as one document.
    for (_, header), texs in tests.items():
        if len(texs) > 1:
            write("render_document", header + "\0".join(texs).encode())
    ce = []
    for line in (TESTDATA / "mhchem" / "cases.tsv").read_bytes().decode().split("\n"):
        if not line:
            continue
        kind, arg = line.split("\t")[:2]
        if kind in ("ce", "pu"):
            arg = unescape(arg)
            ce.append(arg)
            header = bytes([1 if kind == "pu" else 0]) + bytes(5)
            write("mhchem", header + arg.encode())
    if "--dict" in sys.argv[1:]:
        words = set()
        for tex in suite:
            words.update(re.findall(r"\\(?:[A-Za-z]+|.)", tex))
            words.update(re.findall(r"\\(?:begin|end)\{[^{}]*\}", tex))
        for arg in ce:
            words.update(re.findall(r"->|<-|<=>|<->|\^|_|\(\w+\)|\[\w*\]", arg))

        def quote(w):
            return '"' + w.replace("\\", "\\\\").replace('"', '\\"') + '"'

        lines = [quote(w) for w in sorted(words) if w.isascii() and w.isprintable()]
        (FUZZ / "tex.dict").write_text("# Written by scripts/fuzz/corpus.py --dict.\n" + "\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
