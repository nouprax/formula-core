"""Compares the benchmarks' last run with a saved baseline, and fails on a regression.

Usage: compare.py [--threshold 0.15] [--criterion target/criterion] [--summary FILE]

Run the benchmarks on the base with `--save-baseline base`, then on the
change with `--baseline base` (crates/formula-core/benches/render.rs);
criterion writes each benchmark's change in its `change/estimates.json`.
A benchmark regressed when the lower bound of the 95% confidence interval
of its median's change is above the threshold: slower by more than the
threshold even at the most favourable end of what the samples allow (the
median, not the mean, so that a burst on a shared CI machine does not
count). Prints a table of every benchmark (Markdown, also appended to
--summary, as GitHub's $GITHUB_STEP_SUMMARY), and exits 1 if one regressed.
"""

import argparse
import json
import pathlib
import sys


def time(ns):
    """`ns` nanoseconds, in the unit that suits it."""
    for unit, scale in (("s", 1e9), ("ms", 1e6), ("µs", 1e3)):
        if ns >= scale:
            return f"{ns / scale:.3g} {unit}"
    return f"{ns:.3g} ns"


def results(criterion):
    """(id, base median, new median, change, lower bound, upper bound) per benchmark, the last four None for a benchmark the base lacks."""
    for bench in sorted(criterion.glob("**/new/benchmark.json")):
        directory = bench.parent.parent
        full_id = json.loads(bench.read_text())["full_id"]
        new = json.loads((directory / "new" / "estimates.json").read_text())["median"]["point_estimate"]
        change = directory / "change" / "estimates.json"
        base = directory / "base" / "estimates.json"
        if not change.exists() or not base.exists():
            yield full_id, None, new, None, None, None
            continue
        median = json.loads(change.read_text())["median"]
        interval = median["confidence_interval"]
        base = json.loads(base.read_text())["median"]["point_estimate"]
        yield full_id, base, new, median["point_estimate"], interval["lower_bound"], interval["upper_bound"]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--threshold", type=float, default=0.15)
    parser.add_argument("--criterion", type=pathlib.Path, default=pathlib.Path("target/criterion"))
    parser.add_argument("--summary", type=pathlib.Path)
    args = parser.parse_args()

    rows = list(results(args.criterion))
    if not rows:
        sys.exit(f"no benchmark results under {args.criterion}")
    lines = [
        f"### Benchmarks (regression: median slower by more than {args.threshold:.0%} at the 95% lower bound)",
        "",
        "| Benchmark | Base | New | Change | 95% interval | |",
        "| --- | ---: | ---: | ---: | --- | --- |",
    ]
    regressed = []
    for full_id, base, new, change, lower, upper in rows:
        if change is None:
            lines.append(f"| `{full_id}` | | {time(new)} | | | new |")
            continue
        verdict = ""
        if lower > args.threshold:
            verdict = "**regressed**"
            regressed.append(full_id)
        elif upper < -args.threshold:
            verdict = "faster"
        lines.append(
            f"| `{full_id}` | {time(base)} | {time(new)} | {change:+.1%} | {lower:+.1%} … {upper:+.1%} | {verdict} |"
        )
    table = "\n".join(lines) + "\n"
    sys.stdout.write(table)
    if args.summary:
        with args.summary.open("a") as summary:
            summary.write(table)
    if regressed:
        sys.exit(f"{len(regressed)} benchmark(s) regressed: {', '.join(regressed)}")


if __name__ == "__main__":
    main()
