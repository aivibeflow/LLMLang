"""Index observed v1 tag spellings by independently recomputed comparison hash.

Feed the historical classifier's canonical JSON preimages and the active
raw semanticBody values as JSON lines. A tag hit is a lexical upper bound,
never proof of an admitted variant or of typed authoring.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
from unified_size_spelling_e2e import digest
from check_parametric_sums import vectors

DRAFT = Path(__file__).resolve().parents[2] / "draft"


def vocabulary():
    source = (DRAFT / "src/library/canonical_ast.rs").read_text()
    groups = {}
    for name in ("Expression", "Statement", "Place", "Pattern"):
        block = source.split(f"pub enum {name} {{\n", 1)[1].split("\n}", 1)[0]
        tags = []
        rename = None
        for line in block.splitlines():
            if explicit := re.fullmatch(r'    #\[serde\(rename = "(\w+)"\)\]', line):
                rename = explicit[1]
            if variant := re.match(r"    ([A-Z]\w*)[ ,]", line):
                tags.append(rename or re.sub(r"(?<!^)([A-Z])", r"_\1", variant[1]).lower())
                rename = None
        assert len(tags) == len(set(tags)) and not rename
        groups[name] = set(tags)
    return groups


def kinds(node):
    if isinstance(node, dict):
        if isinstance(node.get("kind"), str):
            yield node["kind"]
        for child in node.values():
            yield from kinds(child)
    if isinstance(node, list):
        for child in node:
            yield from kinds(child)


def load(path, wanted=None):
    result = {}
    with path.open() as lines:
        for line in lines:
            tree = json.loads(line)
            key = digest("llmlang-semantic-ast/v1", tree)
            if wanted is None or key in wanted:
                assert result.setdefault(key, tree) == tree
    return result


def inspect(previous, current):
    rows = json.loads((DRAFT / "build/server/tests/fixtures/package_equivalence_snapshot.json").read_bytes())["rows"]
    wanted = Counter(r["body_hash"] for r in rows if r["status"] == "EQUIVALENT")
    historical = load(previous, wanted)
    active = load(current)
    assert len(active) == 274 and len(wanted.keys() & active.keys()) == 107
    assert len(wanted) == 679 and historical.keys() == wanted.keys()
    groups = vocabulary()
    tags = set.union(*groups.values())
    report = {"variants": {k: len(v) for k, v in groups.items()}, "unique_tags": len(tags),
              "historical_rows": sum(wanted[h] for h in historical),
              "unobserved_hashes": sorted(wanted.keys() - historical.keys())}
    observed = set()
    for name, rows in [("historical", historical), ("active", active), ("generic", vectors())]:
        hits = Counter(tag for tree in rows.values() for tag in set(kinds(tree)) & tags)
        report[name] = {"distinct_bodies": len(rows), "tag_count": len(hits), "hits": dict(hits)}
        observed.update(hits)
    report["missing_tags"] = sorted(tags - observed)
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("current", type=Path)
    if not __debug__:
        parser.error("assertions required")
    print(json.dumps(inspect(**vars(parser.parse_args())), indent=2, sort_keys=True))
