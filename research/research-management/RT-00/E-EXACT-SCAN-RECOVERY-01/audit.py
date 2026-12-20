"""Recount archived errors from grouped diagnostics and check their Git source."""

from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.parse import unquote
from zipfile import ZipFile

from replay import archive_data, verified_tree

HERE = Path(__file__).resolve().parent
ARCHIVE = HERE / "hosted-artifact.zip"
ISSUE = re.compile(r"^\[ERROR\] file:///input/(\S+) \(at ([0-9]+):([0-9]+)\) \| File not found")


def audit_coordinates(log, tree, result):
    """Match source locations independently of the scanner replay parser."""
    paths = {row["path"]: row["sha"] for row in tree["tree"] if row["type"] == "blob"}
    source = None
    rows = Counter()
    for line in log.splitlines():
        if line.startswith("[research/") and line.endswith("]:"):
            source = line[1:-2]
        match = ISSUE.match(line)
        if source and match:
            address, row, column = match.groups()
            target, _, fragment = address.partition("#")
            rows[source, int(row), int(column), unquote(target), fragment] += 1
    recorded = Counter((row["source"], row["line"], row["column"], row["target"], row["fragment"])
                       for row in result["error_coordinates"])
    assert rows == recorded and sum(rows.values()) == 82
    sources = {source for source, *_ in rows}
    assert len(sources) == 7
    for source in sources:
        data = subprocess.check_output(["git", "cat-file", "blob", paths[source]])
        lines = data.decode().splitlines()
        for filename, row, column, target, _ in rows:
            if filename == source:
                assert target not in paths and 1 <= row <= len(lines)
                assert 1 <= column <= len(lines[row - 1]) + 1
    assert all(row["source_blob"] == paths[row["source"]] and row["target_present"] is False
               for row in result["error_coordinates"])
    excluded = sum(line.startswith("[EXCLUDED]") for line in log.splitlines())
    assert excluded == 1167 == result["recorded_counts"]["excluded"]
    counts = result["recorded_counts"]
    assert counts["occurrences"] - len(rows) - excluded == counts["accepted"] == 1641
    assert len({target for _, _, _, target, _ in rows}) == 30
    return dict(sorted(Counter(source for source, *_ in rows).items()))


def rejected(call):
    """Require the unchanged reference identity to reject a changed fixture."""
    try:
        call()
    except AssertionError:
        return
    raise AssertionError("negative control was accepted")


def main():
    policy = json.loads((HERE / "protocol.json").read_bytes())
    provenance = json.loads((HERE / "provenance.json").read_bytes())
    tree = json.loads(gzip.decompress((HERE / "tree.json.gz").read_bytes()))
    result = json.loads((HERE / "evidence.json").read_bytes())
    with ZipFile(ARCHIVE) as archive:
        log = archive.read("lychee-report.log").decode()
    assert sha256(ARCHIVE.read_bytes()).hexdigest() == policy["artifact"]["digest"].split(":")[1]
    by_source = audit_coordinates(log, tree, result)

    with TemporaryDirectory() as directory:
        altered = Path(directory) / "archive.zip"
        data = bytearray(ARCHIVE.read_bytes())
        data[len(data) // 2] ^= 1
        altered.write_bytes(data)
        rejected(lambda: archive_data(provenance, policy, altered))
    wrong_run = deepcopy(provenance)
    wrong_run["artifact"]["workflow_run"]["id"] = 44942627405
    rejected(lambda: archive_data(wrong_run, policy))

    for mutation in ("omission", "duplicate", "stale object"):
        changed = deepcopy(tree)
        blobs = [row for row in changed["tree"] if row["type"] == "blob"]
        first, second = blobs[:2]
        if mutation == "omission":
            changed["tree"].remove(first)
        if mutation == "duplicate":
            changed["tree"].append(deepcopy(first))
        if mutation == "stale object":
            first["sha"] = second["sha"]
        rejected(lambda: verified_tree(changed))

    first = result["error_coordinates"][0]
    for changed in (result["error_coordinates"][1:],
                    [first, *result["error_coordinates"]],
                    [{**first, "target": first["target"] + ".stale"}, *result["error_coordinates"][1:]],
                    [{**first, "target_present": True}, *result["error_coordinates"][1:]]):
        rejected(lambda: audit_coordinates(log, tree, {**result, "error_coordinates": changed}))

    print(json.dumps({"by_source": by_source, "rejected_controls": 9}, indent=2))


if __name__ == "__main__":
    main()
