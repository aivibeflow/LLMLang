"""Reconcile every current plan row and exact local evidence identity at one branch pin."""

import argparse
from collections import Counter
import json
from pathlib import Path
import posixpath
import re
import runpy

HERE = Path(__file__).resolve().parent
BASE = runpy.run_path(str(HERE.parent / "PLAN-RECONCILIATION-01/check.py"))
PIN = "6e5c95cd83b8eba15e2f17280db3244a39c764f3"
REGISTRY = "research/research-management/registry"
STUDY_LINK = re.compile(r"\[Study `([a-z0-9]+(?:-[a-z0-9]+)*)`\]\(([^)\s]+)\)")

# Only pre-registry pins use wording and historical totals to identify open work.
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


def historical_scopes(plan, items, checked, output):
    """Reproduce the original prefix-based receipts for pins without a registry."""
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
    open_labels = []
    for item, row in zip(items, output, strict=True):
        if not item["plan_checked"]:
            prefix, = (key for key in labels if item["text"].startswith(key))
            open_labels.append(prefix)
            row.update({"open_scope": labels[prefix], "match_prefix": prefix})
    assert Counter(open_labels) == Counter(labels.keys() - closed)
    # Earlier immutable receipts include initial roadmap scopes even after closure.
    if OPEN_SCOPE_COUNTS in plan:
        scope_counts = Counter(labels[prefix] for prefix in open_labels)
        assert scope_counts.total() == len(items) - checked
        return scope_counts
    return Counter(labels.values())


def registry_scopes(pin, paths, plan, items, output):
    """Match each plan row to one study and its status in the same Git tree."""
    if not items or len(STUDY_LINK.findall(plan)) != len(items):
        raise ValueError("PLAN.md: missing checklist or unmatched study links")
    studies = {}
    for path in paths:
        registry = json.loads(BASE["git"]("show", f"{pin}:{path}"))
        if registry["version"] != 1 or not registry["studies"]:
            raise ValueError(f"{path}: unsupported or empty study registry")
        for study in registry["studies"]:
            identifier, status = study["id"], study["status"]
            if identifier in studies:
                raise ValueError(f"{path}: duplicate study {identifier}")
            if status not in ("completed", "partial", "open"):
                raise ValueError(f"{path}: unknown status for {identifier}")
            studies[identifier] = (path, status)

    counts = Counter()
    for item, row in zip(items, output, strict=True):
        text = item["text"].rstrip()
        links = list(STUDY_LINK.finditer(text))
        line = item["line"]
        if len(links) != 1 or links[0].end() != len(text):
            raise ValueError(f"PLAN.md:{line}: expected one trailing study link")
        identifier, path = links[0].groups()
        if identifier not in studies:
            raise ValueError(f"PLAN.md:{line}: unknown or repeated study {identifier}")
        expected_path, status = studies.pop(identifier)
        if path != expected_path:
            raise ValueError(f"PLAN.md:{line}: {identifier} belongs to {expected_path}")
        if item["plan_checked"] != (status == "completed"):
            raise ValueError(f"PLAN.md:{line}: checkbox disagrees with {identifier} status {status}")
        row["id"] = identifier
        if not item["plan_checked"]:
            row["open_scope"] = Path(path).stem
            counts[row["open_scope"]] += 1

    if studies:
        raise ValueError(f"Studies missing from PLAN.md: {sorted(studies)}")
    return counts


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
    fields = ("line", "area", "section", "plan_checked", "links")
    output = [{key: item[key] for key in fields} for item in items]
    paths = [path for path, entry in inventory.items() if entry["kind"] == "blob"
             and posixpath.dirname(path) == REGISTRY and path.endswith(".json")]
    if paths:
        scope_counts = registry_scopes(pin, paths, plan, items, output)
    else:
        scope_counts = historical_scopes(plan, items, checked, output)

    references = {}
    for item in items:
        for link in item["links"]:
            if "://" not in link and not link.startswith("#"):
                path = posixpath.normpath(link.split("#", 1)[0])
                references[path] = inventory[path]
    print(json.dumps({"pin": pin, "plan": inventory["PLAN.md"]["identity"], "checklist_entries": len(items),
                      "checked": checked, "open": len(items) - checked, "open_by_scope": scope_counts,
                      "references": references, "items": output}, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
