#!/usr/bin/env python3
"""Checks that every code block a tutorial quotes from a sample still matches.

A tutorial (docs/tutorial/*.md) quotes a sample with a fenced block whose
info string names the file and region, e.g. ```js samples/web/main.js#init.
The region is the lines between `// tutorial:init` and the next `// end` in
that file, dedented. The block must equal it, so a tutorial never shows code
the sample no longer has. `--fix` rewrites the blocks from the samples.
"""

import re
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FENCE = re.compile(r"^```(\w+) (\S+)#([\w-]+)\n(.*?)^```$", re.M | re.S)


def region(path: Path, name: str) -> str:
    lines = path.read_text(encoding="utf-8").splitlines()
    start = None
    for i, line in enumerate(lines):
        stripped = line.strip()
        if start is None and stripped == f"// tutorial:{name}":
            start = i + 1
        elif start is not None and stripped == "// end":
            return textwrap.dedent("\n".join(lines[start:i])) + "\n"
    raise LookupError(f"{path.relative_to(ROOT)} has no region '{name}'")


def main() -> int:
    fix = "--fix" in sys.argv
    failures = 0
    for tutorial in sorted((ROOT / "docs" / "tutorial").glob("*.md")):
        text = tutorial.read_text(encoding="utf-8")

        def check(m: re.Match) -> str:
            nonlocal failures
            lang, file, name, body = m.groups()
            try:
                want = region(ROOT / file, name)
            except (LookupError, OSError) as e:
                print(f"{tutorial.relative_to(ROOT)}: {e}")
                failures += 1
                return m.group(0)
            if body != want:
                if not fix:
                    print(f"{tutorial.relative_to(ROOT)}: {file}#{name} differs from the sample")
                    failures += 1
                return f"```{lang} {file}#{name}\n{want}```"
            return m.group(0)

        fixed = FENCE.sub(check, text)
        if fix and fixed != text:
            tutorial.write_text(fixed, encoding="utf-8")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
