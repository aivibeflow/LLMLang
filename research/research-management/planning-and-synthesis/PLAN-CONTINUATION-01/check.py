"""Reconcile every current plan row and exact local evidence identity at one branch pin."""

import argparse
from collections import Counter
import json
from pathlib import Path
import posixpath
import runpy

HERE = Path(__file__).resolve().parent
BASE = runpy.run_path(str(HERE.parent / "PLAN-RECONCILIATION-01/check.py"))
PIN = "6e5c95cd83b8eba15e2f17280db3244a39c764f3"
OPEN_SCOPE_COUNTS = "<!-- reconciliation: count only unchecked entries in open_by_scope -->"
OPEN = {
    "Rebuild the inventory": "corpus-review",
    "Map each material claim": "corpus-review",
    "Keep `UNKNOWN`": "production-correspondence",
    "Run the [agent pilot]": "live-or-sealed-study",
    "Evaluate contract authors and auditors": "live-or-sealed-study",
    "Calibrate the [69 assignments]": "live-or-sealed-study",
    "Run the [A–F contract study]": "live-or-sealed-study",
    "Compare full, bounded and deliberately incomplete contexts": "live-or-sealed-study",
    "Compare profiles on matched tasks": "live-or-sealed-study",
    "[SGLang]": "live-or-sealed-study",
    "[DSPy]": "live-or-sealed-study",
    "[vLLM]": "live-or-sealed-study",
}


ROADMAPS = {
    **{f"VCG-{number:02}:": "native-vcg" for number in range(1, 11)},
    **{f"SMT-{span}:": "certified-solver-and-checker" for span in ("01–06", "07–12", "13–19", "20–31", "32–37", "38–40")},
    **{f"X64-M{number}:": "sel4-x64-verification" for number in range(8)},
}

ROADMAP_CLOSURES = {
    "SMT-01–06:": "research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md",
    "VCG-01:": "research/formal-verification/RT-33/RT-33-NATIVE-VCG-ROUTE-INVENTORY.md",
    "VCG-02:": "research/formal-verification/RT-33/RT-33-VIR-SUBJECT-BINDING.md",
    "VCG-03:": "research/formal-verification/RT-33/RT-33-VCG-SOURCE-ATTRIBUTION.md",
    "VCG-04:": "research/formal-verification/RT-33/RT-33-VCG-PROJECTED-CALL.md",
    "VCG-05:": "research/formal-verification/RT-33/RT-33-VCG-SMT-WIRE-AUDIT.md",
    "VCG-06:": "research/formal-verification/RT-33/RT-33-VCG-CHECKER-PDG.md",
    "VCG-07:": "research/formal-verification/RT-33/RT-33-VCG-REGENERATION-CACHE.md",
    "VCG-08:": "research/formal-verification/RT-33/RT-33-VCG-WHY3-DIFFERENTIAL.md",
    "VCG-09:": "research/formal-verification/RT-33/RT-33-VCG-COMPLETE-ARTIFACT.md",
}


def main():
    """Archive stable checklist links and keep evidence presence distinct from full review."""
    git = BASE["git"]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pin", default=PIN)
    args = parser.parse_args()
    pin = git("rev-parse", "--verify", f"{args.pin}^{{commit}}").strip()
    inventory = {}
    for entry in git("ls-tree", "-rtz", pin).split("\0"):
        if entry:
            metadata, path = entry.split("\t", 1)
            _, kind, identity = metadata.split()
            inventory[path] = {"kind": kind, "identity": identity}

    plan = git("show", f"{pin}:PLAN.md")
    items = BASE["collect"](plan)
    checked = sum(item["plan_checked"] for item in items)
    roadmap_rows = [item for item in items if item["text"].startswith(tuple(ROADMAPS))]
    assert len(roadmap_rows) in (0, len(ROADMAPS))
    labels = OPEN | ROADMAPS if roadmap_rows else OPEN
    closed = set()
    for item in roadmap_rows:
        if item["plan_checked"]:
            prefix, = (key for key in ROADMAP_CLOSURES if item["text"].startswith(key))
            assert ROADMAP_CLOSURES[prefix] in item["links"]
            closed.add(prefix)
    assert (len(items), checked) == (79 + len(roadmap_rows), 67 + len(closed))
    output = []
    open_labels = []
    references = {}
    for item in items:
        disposition = None
        if not item["plan_checked"]:
            prefix, = (key for key in labels if item["text"].startswith(key))
            disposition = labels[prefix]
            open_labels.append(prefix)
        for link in item["links"]:
            if "://" not in link and not link.startswith("#"):
                path = posixpath.normpath(link.split("#", 1)[0])
                references[path] = inventory[path]
        row = {key: item[key] for key in ("line", "area", "section", "plan_checked", "links")}
        if disposition:
            row.update({"open_scope": disposition, "match_prefix": prefix})
        output.append(row)
    assert Counter(open_labels) == Counter(labels.keys() - closed)
    # Earlier immutable receipts include initial roadmap scopes even after closure.
    if OPEN_SCOPE_COUNTS in plan:
        scope_counts = Counter(labels[prefix] for prefix in open_labels)
        assert scope_counts.total() == len(items) - checked
    else:
        scope_counts = Counter(labels.values())
    print(json.dumps({"pin": pin, "plan": inventory["PLAN.md"]["identity"], "checklist_entries": len(items),
                      "checked": checked, "open": len(items) - checked, "open_by_scope": scope_counts,
                      "references": references, "items": output}, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
