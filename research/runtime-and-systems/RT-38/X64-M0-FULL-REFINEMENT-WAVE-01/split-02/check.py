"""Reconstruct phase ownership from the pre-existing unsplit dependency DAG."""
from collections import Counter
from pathlib import Path
import sys
import json


def expected(extra=None):
    path = Path(__file__).resolve().parent.parent / "split-01/graph.tsv"
    rows = [line.split("\t") for line in path.read_text().splitlines()[5:]]
    base = {name: (digest, edges) for phase, name, digest, edges in rows if phase != "CRefine"}
    owners = {}
    cuts = {
        "Cut": ["AInvs.ArchRetype_AI"],
        "Schedule": ["AInvs.ArchDetSchedSchedule_AI"],
        "Levity": ["Refine.LevityCatch"],
        **(extra or {}),
        "Design": ["Refine.ArchRefine"],
    }
    for suffix, roots in cuts.items():
        if not roots or any(root not in base or root in owners for root in roots):
            raise ValueError(roots)
        stack = list(roots)
        while stack:
            node = stack.pop()
            if node in base and node not in owners:
                owners[node] = "RT38_PC99_" + suffix
                stack.extend(base[node][1].split(","))
        if suffix == "Levity":
            boundary = "Refine.InvariantsPre_H"
            if boundary in owners or not set(base[boundary][1].split(",")) <= owners.keys():
                raise ValueError("boundary not isolated")
    return [(owners.get(name, phase), name, digest, edges)
            for phase, name, digest, edges in rows]


def check(lines, extra=None):
    rows = [tuple(line.split("\t")) for line in lines]
    delta = Counter(expected(extra))
    delta.subtract(rows)
    if any(delta.values()):
        raise ValueError(next(item for item in delta if delta[item]))
    return dict(Counter(row[0] for row in rows))


if __name__ == "__main__":
    lines = Path(sys.argv[1]).read_text().splitlines()
    extra = json.loads(Path(sys.argv[2]).read_text()) if len(sys.argv) == 3 else None
    print(check(lines, extra))
    fields = lines[0].split("\t")
    for control, replacement in [
        ("omission", []), ("duplicate", [lines[0]] * 2),
        ("stage", ["CRefine\t" + "\t".join(fields[1:])]),
        ("digest", ["\t".join(fields[:2] + ["0" * 40, fields[3]])]),
        ("edge", [lines[0] + ",Main"]),
    ]:
        try:
            check(replacement + lines[1:], extra)
        except ValueError:
            print(control, "rejected")
        else:
            raise SystemExit(control + " accepted")
