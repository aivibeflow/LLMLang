"""Check repository baseline pins, exact upstream metadata and chronological replay evidence."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import platform
import re
import subprocess
import tarfile
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TREE = "fdc0c642d4c8f37252906ffa4d41b28b02063ecd"
SOURCE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
RT11_REPORT = "research/toolchain-and-collaboration/RT-11/RT-11-ACTION-TIMING-INSTRUMENTATION-2026-11-24.md"
RT11_OLD = "1b1204056cab9ecdf02d4a13a71fd3d44e86eb1d"
RT11_BASE = "1b1204016daa6db52cefd311c6abaa4ac37a32d6"
RT11_PUBLISHED = "e8a197a84262eca430b4549ee1d28c1cfdd8fbdd"
RT24_BASE = "66863d1684fa366425c36961d60c57395c0511d0"
RT24_PUBLISHED = "017e64b87c87371309197a392165258b8b088dd1"
INTERFACE_HEAD = "61f434b5e9f3a1cc58876db4b180cedc0ad90780"
RELEASE = "769124de60692b1ad9f52596a1db439f4fccd8f6"
UPSTREAM = {
    "l4v": ("12c300e75bb0ca0c82f76496fafacd7e614c0aba", "README.md",
            "0c25141c8a78f325cc6a2f22cf326a991767781a19027359324712af29ab0539"),
    "seL4": ("62e345c240a15671484530b4e6e069ce266c28d7", "CMakeLists.txt",
             "c7ccc24cd4be76d51ae287405bc127089f5c45bb5d3d4b4e70e0db70ac4bfa1a"),
}
FIELD = re.compile(
    r"^\s*(?:[-*]\s+)?\*\*(?:[a-z\s-]*baseline(?:\s+(?:main|reviewed|commit|revision))?|"
    r"source revision|repository revision|llmlang revision|llmlang commit)(?::\*\*|\*\*)\s*", re.I
)
OID = re.compile(r"(?<![a-f0-9])[a-f0-9]{40}(?![a-f0-9])", re.I)


def git(*args, input=None):
    """Read exact objects from the project repository."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), input=input, timeout=90)


def hash_bytes(raw):
    """Return the byte digest independently of Git object framing."""
    return sha256(raw).hexdigest()


def source(revision, path):
    """Read an exact tracked file from one tree."""
    return git("show", f"{revision}:{path}")


def census():
    """Scan candidate repository OIDs in explicit research metadata fields."""
    fields, seen = defaultdict(list), 0
    with tarfile.open(fileobj=BytesIO(git("archive", TREE, "research")), mode="r:") as archive:
        for item in archive:
            if not item.isfile() or Path(item.name).suffix not in (".md", ".mdx"):
                continue
            seen += 1
            raw = archive.extractfile(item).read()
            for index, line in enumerate(raw.decode().splitlines(), 1):
                if FIELD.match(line):
                    for oid in dict.fromkeys(OID.findall(line)):
                        fields[oid].append({"source": item.name, "line": index, "source_sha256": hash_bytes(raw)})
    resolutions = git("cat-file", "--batch-check", "--buffer",
                      input="".join(f"{oid}\n" for oid in sorted(fields)).encode()).decode().splitlines()
    classes = {}
    upstream = {row[0] for row in UPSTREAM.values()}
    for resolution in resolutions:
        oid, object_type, *_ = resolution.split()
        if oid == RT11_OLD:
            assert object_type == "missing"
            classes[oid] = "wrong-internal-reference"
        elif oid in upstream:
            classes[oid] = "external-sel4-release-reference"
        else:
            assert object_type == "commit", resolution
            classes[oid] = "internal-commit"
    counts = Counter(classes.values())
    return {"markdown_files": seen, "distinct_pins": len(fields), "occurrences": sum(map(len, fields.values())),
            "classifications": counts, "pins": {oid: {"classification": classes[oid], "sources": refs}
                                                for oid, refs in sorted(fields.items())}}


def verify_upstream(folder):
    """Read pins from an exact release manifest and verify the retrieved source bytes."""
    raw = (folder / "sel4-release17-pinned.xml").read_bytes()
    assert hash_bytes(raw) == "18d3c99282878462b2c863c79f1dad9bb5bb86666329d411f468deb3d7302f3a"
    manifest = {row.attrib["name"]: row.attrib["revision"] for row in ElementTree.fromstring(raw).findall("project")}
    result = {"manifest_revision": RELEASE, "manifest_path": "17.0.0.xml", "manifest_sha256": hash_bytes(raw)}
    for repository, (commit, remote_path, expected) in UPSTREAM.items():
        actual = hash_bytes((folder / f"revision-{repository}.txt").read_bytes())
        assert actual == expected and manifest[repository] == commit
        result[repository] = {"revision": commit, "path": remote_path, "sha256": actual}
    return result


def rt11(replay):
    """Separate correct base identity, executed runner revision and comparable categorical results."""
    prior = json.loads((ROOT / "research/toolchain-and-collaboration/benchmarks/rt11-action-timing-linux-2026-11-24.json").read_text())
    actual = json.loads(replay.read_text())
    assert len(prior["runs"]) == len(actual["runs"]) == 2
    counts = []
    for historical, fresh in zip(prior["runs"], actual["runs"], strict=True):
        assert historical["base_revision"] == RT11_BASE
        assert all(historical[key] == fresh[key] for key in ("compiler", "target", "unsafe_verification_key_witness"))
        key_fields = ("linkage", "phase", "compile_provider", "compile_caller", "link",
                      "verify_projected", "verify_whole_snapshot")
        old_rows = [{k: row[k] for k in key_fields} for row in historical["action_counts"]]
        new_rows = [{k: row[k] for k in key_fields} for row in fresh["action_counts"]]
        assert len(new_rows) == 12 and old_rows == new_rows
        counts.append(new_rows)
    binary = f"{SOURCE}/src/binding_build_benchmark.py"
    base, published = (source(revision, binary) for revision in (RT11_BASE, RT11_PUBLISHED))
    assert b"--timings" not in base and b"--timings" in published
    status = git("show", "-s", "--format=%s", RT11_BASE).decode().strip()
    assert status.endswith("(#411)") and RT11_BASE in (ROOT / RT11_REPORT).read_text()
    return {"original_reference": RT11_OLD, "corrected_base": RT11_BASE, "base_title": status,
            "published_runner": RT11_PUBLISHED, "runner_path": binary, "runner_sha256": hash_bytes(published),
            "base_runner_sha256": hash_bytes(base), "per_run_action_counts": counts,
            "witness": actual["runs"][0]["unsafe_verification_key_witness"]}


def rt24(log):
    """Check the resolved baseline, publication-specific test source and observed test set."""
    fixture = f"{SOURCE}/tests/test_rt24_merge_tree_gate.py"
    paths = git("ls-tree", "-r", "--name-only", RT24_BASE, fixture).decode().splitlines()
    assert not paths
    tests = re.findall(r"^(test_.*?) \.\.\. ok$", log.read_text(), re.M)
    assert len(tests) == 7 and log.read_text().endswith("\nOK\n")
    return {"baseline": RT24_BASE, "parent": git("rev-parse", f"{RT24_BASE}^").decode().strip(),
            "test_publication": RT24_PUBLISHED, "test_path": fixture,
            "test_sha256": hash_bytes(source(RT24_PUBLISHED, fixture)), "passed": tests}


def main():
    """Write the exact metadata census and independent replay projections."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="directory with retrieved pinned upstream files and replay output")
    options = parser.parse_args()
    official_tree = git("rev-parse", "c0340243ff1a9789278c14e79076b541b3eaa34f^{tree}").decode().strip()
    assert git("rev-parse", f"{INTERFACE_HEAD}^{{tree}}").decode().strip() == official_tree
    print(json.dumps({"research_pin": TREE, "python": platform.python_version(),
                      "metadata": census(), "upstream": verify_upstream(options.work),
                      "rt11": rt11(options.work / "rt11-baseline-replay.json"),
                      "rt24": rt24(options.work / "rt24-publication-tests.log"),
                      "interface_pr": {"head": INTERFACE_HEAD, "common_tree": official_tree}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
