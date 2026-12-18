"""Replay the earlier relationship screen at the audited source and branch revisions."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SCANNER = HERE.parent / "CURRENT-CORPUS-RELATIONSHIPS-01"
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
FOLLOW_UP = "41e87eb8f8ab366b09fea096d0b6c0c76d731d23"
sys.path.insert(0, str(SCANNER))
import audit


def screen(revision):
    """Use the same parser and signal rules against an exact supplied revision."""
    audit.BASE = revision
    docs, contents, known = audit.load_tree(ROOT)
    controls = []
    for row in known["controls"]:
        corrected = []
        for path, old_blob in zip(row["paths"], row["blobs"], strict=True):
            if path not in docs:
                path, = [known_path for known_path, blob in docs.items() if blob == old_blob]
            corrected.append((path, old_blob, docs[path]))
        controls.append(corrected)
    current = {"controls": [{**row, "paths": [entry[0] for entry in revised],
                             "blobs": [entry[2] for entry in revised]}
                            for row, revised in zip(known["controls"], controls, strict=True)]}
    screened = audit.analyze(docs, contents, current)
    for result, revised in zip(screened["known_controls"], controls, strict=True):
        del result["unchanged_blobs"]
        result["identity_comparison"] = {path: {"archived": old, "pinned": latest} for path, old, latest in revised}
    return screened


def key(row):
    """Identify a pair independently of where the extractor found its signals."""
    return row["first"], row["second"]


def delta(base, after):
    """Preserve new and removed relationships with their absolute source coordinates."""
    initial = {key(row): row for row in base["candidates"]}
    latest = {key(row): row for row in after["candidates"]}
    added = [latest[pair] for pair in sorted(latest.keys() - initial.keys())]
    removed = [initial[pair] for pair in sorted(initial.keys() - latest.keys())]
    changed = [{"first": first, "second": second,
                "before_modes": sorted(initial[first, second]["sources"]),
                "after_modes": sorted(latest[first, second]["sources"])}
               for first, second in sorted(initial.keys() & latest.keys())
               if initial[first, second]["sources"].keys() != latest[first, second]["sources"].keys()]
    return {"added": added, "removed": removed, "changed_signal_modes": changed,
            "added_by_signal": dict(sorted(Counter(mode for row in added for mode in row["sources"]).items()))}


def summarize(revision, report):
    """Retain the screen totals, exact control observations and detached documents."""
    return {"revision": revision, "unique_pairs": len(report["candidates"]),
            **{name: report[name] for name in (
                "research_markdown", "distinct_research_blobs", "candidate_counts", "known_controls",
                "repeated_markdown_blob_groups", "zero_tracked_markdown_inbound", "unreached_research",
            )}}


def main():
    """Output a deterministic relationship delta and source identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default=BASE)
    parser.add_argument("--follow-up", default=FOLLOW_UP)
    args = parser.parse_args()
    audit.verify_parsing()
    base, follow_up = screen(args.base), screen(args.follow_up)
    old = base["source_blobs"]
    current = follow_up["source_blobs"]
    print(json.dumps({
        "scanner_sha256": sha256((SCANNER / "audit.py").read_bytes()).hexdigest(),
        "base": summarize(args.base, base), "follow_up": summarize(args.follow_up, follow_up),
        "documents": {
            "added": {path: current[path] for path in sorted(current.keys() - old.keys())},
            "removed": {path: old[path] for path in sorted(old.keys() - current.keys())},
            "changed": {path: [old[path], current[path]]
                        for path in sorted(current.keys() & old.keys()) if old[path] != current[path]},
        },
        "relationships": delta(base, follow_up),
    }, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
