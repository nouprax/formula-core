"""Keeps the records of run.mjs whose packages formula-core has.

Usage: select.py records.jsonl packages out.tsv

packages is a comma-separated list. Each output line is: packages,
display (1 or 0), TeX, the result the test recorded (OK or ERR:message),
test name, options (JSON); backslashes, line breaks and tabs escaped.
truth.mjs then replaces the result with MathJax's own.
"""

import html
import json
import re
import sys


# tagformat's options are JavaScript functions, which the records keep only
# as "__opaque__". formula-core takes them as templates ({n} the number,
# {tag} the tag), so each test's functions are written out here by hand,
# from TagFormat.test.ts. `id` and `url`, which only make MathML ids and
# URLs (formula-core rejects them), are left out. truth.mjs turns the
# templates back into functions for MathJax.
TAGFORMAT = {
    "Basic tag": {"number": "A{n}", "tag": "[{tag}]"},
    "Text tag": {"number": "A{n}", "tag": "[{tag}]"},
    "Ref": {"number": "A{n}", "tag": "[{tag}]"},
    "Eqref": {"number": "A{n}", "tag": "[{tag}]"},
    "Custom ref": {"ref": "**{tag}**"},
    "Array tag": {"tag": "|{tag}|"},
    "Array tag with empty entry": {"tag": "{tag}."},
    "Array tag with null entry": {"tag": "{tag}."},
}


# Begingroup.test.ts gives the input jax `formatError: (jax, err) => {
# throw err; }`, which is how the recording set-up (helpers.mjs) already
# reports every test's errors and which only decides how an error is
# reported, not which: the option is left out.
THROWS_ERRORS = {"Begingroup.test.ts"}


def templates(r):
    """The record's options, tagformat's functions as templates."""
    options = r.get("options") or {}
    if r["file"] == "TagFormat.test.ts" and "tagformat" in options:
        name = r["test"].removeprefix("Tagformat > ")
        options = {**options, "tagformat": TAGFORMAT[name]}
    if r["file"] in THROWS_ERRORS:
        options = {k: v for k, v in options.items() if k != "formatError"}
    return options


def escape(s):
    return s.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


def main():
    records, packages, out = sys.argv[1], set(sys.argv[2].split(",")), sys.argv[3]
    kept = skipped = 0
    with open(records) as src, open(out, "w", newline="") as dst:
        for line in src:
            r = json.loads(line)
            r["options"] = templates(r)
            ps = r["packages"]
            if (
                not all(isinstance(p, str) and p in packages for p in ps)
                or "__opaque__" in json.dumps(r.get("options", {}))
                or not r["tex"]
            ):
                skipped += 1
                continue
            if r.get("expectError"):
                result = "ERR:" + r.get("error", "")
            else:
                m = re.search(r'data-mjx-error="([^"]*)"', r.get("mml", ""))
                result = "ERR:" + html.unescape(m.group(1)) if m else "OK"
            fields = [
                ",".join(ps),
                "1" if r.get("display", True) else "0",
                escape(r["tex"]),
                escape(result),
                escape(r["file"] + " > " + r["test"]),
                json.dumps(r.get("options") or {}),
            ]
            dst.write("\t".join(fields) + "\n")
            kept += 1
    print(f"kept {kept}, skipped {skipped}")


main()
