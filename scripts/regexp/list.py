"""Writes regexp::sources's MATHJAX and NOT_COMPILED from regexps.txt.

Each line of regexps.txt names a row of testdata/regexp/mathjax.tsv by its
site (`file:line`, with `#n` for the n-th regexp on a line, from 1):

    C site            compiled
    N site reason     not compiled, and why

    python3 scripts/regexp/list.py
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
TSV = ROOT / "crates/formula-core/testdata/regexp/mathjax.tsv"
SOURCES = ROOT / "crates/formula-core/src/tex/regexp/sources.rs"
LIST = pathlib.Path(__file__).resolve().parent / "regexps.txt"


def unescape(s):
    out, i = [], 0
    while i < len(s):
        if s[i] == "\\" and i + 1 < len(s):
            out.append({"t": "\t", "n": "\n"}.get(s[i + 1], s[i + 1]))
            i += 2
        else:
            out.append(s[i])
            i += 1
    return "".join(out)


def rust(s):
    hashes = "#" * (max((len(m) for m in re.findall(r'"(#*)', s)), default=-1) + 1)
    if '"' in s or "#" in s:
        return f'r{hashes}"{s}"{hashes}'
    return f'r"{s}"'


rows = {}
for line in TSV.read_text().splitlines():
    site, kind, src, flags = line.split("\t")
    n = sum(1 for k in rows if k.split("#")[0] == site) + 1
    rows[f"{site}#{n}"] = (site, unescape(src), unescape(flags))


def entry(*fields):
    """A tuple of the list, laid out as rustfmt lays it out: on one line
    if its fields fit in rustfmt's 60 columns for them, else one a line."""
    one = ", ".join(fields)
    if len(one) <= 60:
        return f"    ({one}),"
    return "    (\n" + "".join(f"        {f},\n" for f in fields) + "    ),"


compiled, not_compiled = [], []
for line in LIST.read_text().splitlines():
    if not line.strip() or line.startswith("//"):
        continue
    kind, rest = line.split(" ", 1)
    site, _, reason = rest.partition(" ")
    key = site if "#" in site else site + "#1"
    s, src, flags = rows[key]
    if kind == "C":
        compiled.append(entry(rust(s), rust(src), rust(flags)))
    else:
        assert reason, line
        not_compiled.append(entry(rust(s), rust(src), rust(reason)))

text = SOURCES.read_text()
text = re.sub(
    r"(pub\(crate\) const MATHJAX: &\[\(&str, &str, &str\)\] = &\[\n).*?(\n\];)",
    lambda m: m.group(1) + "\n".join(compiled) + m.group(2),
    text,
    flags=re.S,
)
text = re.sub(
    r"(pub\(crate\) const NOT_COMPILED: &\[\(&str, &str, &str\)\] = &\[\n).*?(\n\];)",
    lambda m: m.group(1) + "\n".join(not_compiled) + m.group(2),
    text,
    flags=re.S,
)
SOURCES.write_text(text)
print(len(compiled), "compiled,", len(not_compiled), "not")
