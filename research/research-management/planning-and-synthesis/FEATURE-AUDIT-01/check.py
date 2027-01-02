"""Validate full registry coverage, audited interaction sets and the research input pin."""

import argparse
from collections import Counter
import csv
from itertools import combinations
import json
from math import comb
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "fd6679dbd01e24888af6f6d884cb9a669ceace8d"
REGISTRY = "FEATURE-REGISTRY.md"
PLAN = "PLAN.md"
REGISTER = "RESEARCH.md"
DEPENDENCIES = "research/research-management/RESEARCH-DEPENDENCY-MAP.md"
TAXONOMY = "research/research-management/RESEARCH-TAXONOMY.md"
OPTIONS = "research/research-management/RESEARCH-OPTION-MATRIX-01.md"
ADR_PREFIX = "draft/adr/"
CLASSIFICATIONS = {"Compatible", "Conditional", "Conflict", "Impossible", "Unresolved", "Not Selected"}


def git(*args):
    """Read immutable tracked inputs from the named repository revision."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=30).decode()


def path_at(revision, path):
    """Return one exact blob and its source text."""
    return git("rev-parse", f"{revision}:{path}").strip(), git("show", f"{revision}:{path}")


def table(path):
    """Load the authored machine-readable assessment table."""
    with (HERE / path).open(newline="") as source:
        return list(csv.DictReader(source, delimiter="\t"))


def unique(records):
    """Check uniqueness before turning stable identifiers into a set."""
    result = set(records)
    assert len(result) == len(records)
    return result


def registry(text):
    """Read the stable feature rows and original decision disposition."""
    pattern = r"^\| (F-[A-Z]+-\d+) \| ([^|]+) \| [^|]+ \| ([^|]+) \| [^|]+ \|"
    rows = re.findall(pattern, text, flags=re.MULTILINE)
    unique([key for key, _, _ in rows])
    return {key: {"title": title.strip(), "registry_status": status.strip()} for key, title, status in rows}


def main():
    """Join each feature to reviewed evidence and identify the unclassified pair remainder."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", default=BASELINE)
    args = parser.parse_args()
    baseline = git("rev-parse", args.baseline).strip()
    inputs = {path: path_at(baseline, path) for path in (REGISTRY, PLAN, REGISTER, DEPENDENCIES, TAXONOMY, OPTIONS)}
    features = registry(inputs[REGISTRY][1])
    edges = unique(re.findall(r"^\| (DEP-\d+) \|", inputs[DEPENDENCIES][1], flags=re.MULTILINE))
    questions = set(re.findall(r"^#### [\d.]+ (LL-\d+) ", inputs[PLAN][1], flags=re.MULTILINE))
    bibliography = json.loads((HERE / "sources.json").read_text())
    for entry in bibliography.values():
        assert set(entry["edges"]) <= edges
        assert set(entry["questions"]) <= questions
        entry["sources"] = {path: path_at(baseline, path)[0] for path in entry["sources"]}
    assessed = table("assessment.tsv")
    assert unique([row["feature"] for row in assessed]) == set(features)
    for row in assessed:
        assert row["class"] in CLASSIFICATIONS and row["evidence"] in bibliography and row["condition"]
        if row["class"] == "Not Selected":
            assert features[row["feature"]]["registry_status"] == "Not selected"
        row.update(features[row["feature"]])
    interactions = table("interactions.tsv")
    unique([row["id"] for row in interactions])
    represented = set()
    higher_order = 0
    for row in interactions:
        row["features"] = row["features"].split(",")
        row["evidence"] = row["evidence"].split(",")
        assert row["class"] in CLASSIFICATIONS and len(unique(row["features"])) >= 2
        assert set(row["features"]) <= set(features) and set(row["evidence"]) <= set(bibliography)
        assert row["requirement_and_boundary"]
        if len(row["features"]) == 2:
            represented.add(tuple(sorted(row["features"])))
        else:
            higher_order += 1
    # A group assessment does not silently assign the same result to its component pairs.
    indexed = list(combinations(sorted(features), 2))
    unclassified = sorted(set(indexed) - represented)
    assert len(indexed) == comb(len(features), 2)
    adr = {}
    for path in git("ls-tree", "-r", "--name-only", baseline, ADR_PREFIX).splitlines():
        if not path.endswith(".md"):
            continue
        oid, data = path_at(baseline, path)
        status = re.search(r"^[-*]?\s*\*\*Status:?\*\*:?\s*(\S.*)$", data, flags=re.MULTILINE)
        if status:
            adr[path] = {"blob": oid, "status": status[1].strip()}
    assert adr["draft/adr/014-git-semantic-merge.md"]["status"].startswith("Accepted")
    print(json.dumps({
        "baseline": baseline, "input_blobs": {path: oid for path, (oid, _) in inputs.items()},
        "coverage": {"features": len(features), "feature_classes": dict(Counter(row["class"] for row in assessed)),
                     "dependency_edges_indexed": len(edges), "open_questions_indexed": len(questions),
                     "explicit_group_assessments": higher_order, "explicit_pair_assessments": len(represented),
                     "pairs_default_unresolved": len(unclassified),
                     "pair_default_rule": "Unresolved unless explicitly evaluated as a pair. Group findings have their own scope."},
        "assessments": assessed, "interactions": interactions, "bibliography": bibliography, "adr_status": adr,
    }, indent=2))


if __name__ == "__main__":
    main()
