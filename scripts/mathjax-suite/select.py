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


def escape(s):
    return s.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t")


def main():
    records, packages, out = sys.argv[1], set(sys.argv[2].split(",")), sys.argv[3]
    kept = skipped = 0
    with open(records) as src, open(out, "w", newline="") as dst:
        for line in src:
            r = json.loads(line)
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
