"""Recompute nearest-rank p50/p95 in milliseconds from the committed measurements."""
import collections
import json
import math
from pathlib import Path


def records(name):
    for line in Path(__file__).with_name(name + ".jsonl").read_text(encoding="utf-8").splitlines():
        yield json.loads(line)


def percentiles(samples):
    if not samples:
        return "n/a"
    ordered = sorted(samples)
    return "/".join(str(ordered[math.ceil(q * len(samples)) - 1]) for q in (.50, .95))


def wire(name):
    scenarios = collections.defaultdict(list)
    for row in records(name):
        scenarios[row["scenario"]].append(row)
    for scenario, rows in sorted(scenarios.items()):
        passed = [r for r in rows if r["ok"]]
        print(name, scenario, f"{len(passed)}/{len(rows)}", *[
            percentiles([r[k] - r["endpoint_ms"] for r in passed])
            for k in ("feedback_ms", "answer_ms" if scenario == "answer" else "action_ms", "done_ms")])


if __name__ == "__main__":
    for source in ("freefall-windows", "nosedive-wire", "nosedive-resolved"):
        wire(source)
    groups = collections.defaultdict(list)
    for run in records("vision-windows"):
        groups[run["agent"], run["model"]].append(run["row"])
    for pair, rows in groups.items():
        ok = [r for r in rows if r["outcome"] == "passed"]
        print(*pair, collections.Counter(r["outcome"] for r in rows),
              *[percentiles([r[k] for r in ok]) for k in ("firstMs", "elapsedMs")])
