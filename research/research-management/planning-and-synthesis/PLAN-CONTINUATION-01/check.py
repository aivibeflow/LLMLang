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

    items = BASE["collect"](git("show", f"{pin}:PLAN.md"))
    checked = sum(item["plan_checked"] for item in items)
    assert (len(items), checked) == (79, 67)
    output = []
    open_labels = []
    references = {}
    for item in items:
        disposition = None
        if not item["plan_checked"]:
            prefix, = (key for key in OPEN if item["text"].startswith(key))
            disposition = OPEN[prefix]
            open_labels.append(prefix)
        for link in item["links"]:
            if "://" not in link and not link.startswith("#"):
                path = posixpath.normpath(link.split("#", 1)[0])
                references[path] = inventory[path]
        row = {key: item[key] for key in ("line", "area", "section", "plan_checked", "links")}
        if disposition:
            row.update({"open_scope": disposition, "match_prefix": prefix})
        output.append(row)
    assert Counter(open_labels) == Counter(OPEN.keys())
    print(json.dumps({"pin": pin, "plan": inventory["PLAN.md"]["identity"], "checklist_entries": len(items),
                      "checked": checked, "open": len(items) - checked, "open_by_scope": Counter(OPEN.values()),
                      "references": references, "items": output}, ensure_ascii=False, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
