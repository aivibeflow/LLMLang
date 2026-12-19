"""Exercise exact recursive typed LLMLang under Dafny P05's structural count contract."""

import argparse
import ctypes
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import platform
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(cells: CConstPtr<I64>, root: I64) -> U64"
EMPTY = None


def fingerprint(path):
    """Bind an exact tool or source file."""
    return sha256(path.read_bytes()).hexdigest()


@cache
def shapes(size):
    """Enumerate every ordered binary-tree shape with the specified number of nodes."""
    if size == 0:
        return (EMPTY,)
    return tuple((left, right) for count in range(size) for left in shapes(count)
                 for right in shapes(size - count - 1))


def all_inputs():
    """Pair the exhaustive small shapes and fixed deep controls with two root offsets."""
    for size in range(9):
        for tree in shapes(size):
            for padding in (0, 2):
                yield tree, size, padding
    tree = EMPTY
    for depth in range(1, 257):
        tree = (EMPTY, tree)
        if depth in (16, 32, 64, 128, 256):
            for padding in (0, 2):
                yield tree, depth, padding


def encode(tree, cells):
    """Allocate each parent after its children and return its actual native root index."""
    if tree is EMPTY:
        return -1
    left, right = (encode(child, cells) for child in tree)
    entry = len(cells) // 2
    cells.extend((left, right))
    return entry


def validate(cells, root, prefix):
    """Independently walk stored edges, checking rank, unique visits and exact coverage."""
    seen = set()

    def visit(index):
        """Decode one proper subtree from the stored child indices."""
        if index == -1:
            return EMPTY
        assert prefix <= index < len(cells) // 2 and index not in seen
        seen.add(index)
        low, high = cells[2 * index:2 * index + 2]
        assert -1 <= low < index and -1 <= high < index
        return visit(low), visit(high)

    restored = visit(root)
    assert seen == set(range(prefix, len(cells) // 2))
    return restored, len(seen)


def faulty_count(tree):
    """Evaluate the exact left-for-right substitution as a separate expectation."""
    if tree is EMPTY:
        return 0
    return 1 + 2 * faulty_count(tree[0])


def publish(client, name, template, mutant):
    """Check exact recursive subject identity, publication and native authority premise."""
    body = template.replace("PACKAGE", name)
    if mutant:
        assert body.count("count(cells, right)") == 1
        body = body.replace("count(cells, right)", "count(cells, left)")
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "p05", [
        VERSION, PLAIN, function("count", SIGNATURE, body), *binding("count", exported=True),
    ]))
    implementation = edited["identities"]["count"]
    row = read_object(client, f"llmlang://workspace/{edited['workspace_id']}/object/functions/{implementation}")
    assert row["row"]["canonical_body"] == body
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    boundary, = report["primitive_boundaries"]
    assert boundary["implementation_hash"] == implementation and boundary["primitive"] == "unsafe_source"
    assert report["status"] == "ASSUMPTIONS_RECORDED" and boundary["status"] == "ASSUMED"
    assert not report["checks"] and "calls" not in report
    callee, = (edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"] if edge["relation"] == "Callee")
    required, = (edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"]
                 if edge["relation"] == "RequiredContract")
    assert callee == implementation and required == edited["identities"]["plain"]
    published = client.call("commit_workspace", scope(edited))
    return published, {"identities": edited["identities"], "subject_sha256": row["content_hash"],
                       "status": report["status"], "callee_edge": callee, "required_contract": required,
                       "behavioral_checks": len(report["checks"]), "boundary": boundary}


def compare(path, mutant):
    """Check exact counts, preserved memory and disagreement on asymmetric tree shapes."""
    native = ctypes.CDLL(path).llmlang_c_count
    native.argtypes = ctypes.POINTER(ctypes.c_int64), ctypes.c_int64
    native.restype = ctypes.c_uint64
    source, results = sha256(), sha256()
    cases, failures, null_empty, deep = 0, 0, 0, 0
    first = None
    for tree, expected, padding in all_inputs():
        cells = [-1, -1] * padding
        root = encode(tree, cells)
        restored, count = validate(cells, root, padding)
        assert restored == tree and count == expected
        allocated = (ctypes.c_int64 * len(cells))(*cells) if cells else None
        observed = native(allocated, root)
        assert allocated is None or list(allocated) == cells
        assert observed == (faulty_count(tree) if mutant else expected), (tree, observed, expected)
        cases += 1
        null_empty += int(allocated is None)
        deep += int(expected > 8)
        if observed != expected:
            failures += 1
            if first is None:
                first = {"cells": cells, "root": root, "expected": expected, "observed": observed}
        source.update(struct.pack(f">{len(cells) + 3}q", padding, root, len(cells), *cells))
        results.update(struct.pack(">Q", observed))
    assert bool(failures) == mutant
    return {"cases": cases, "null_empty_inputs": null_empty, "deep_inputs": deep, "wrong_counts": failures,
            "first_wrong_count": first, "inputs_sha256": source.hexdigest(), "counts_sha256": results.hexdigest()}


def main():
    """Check the structural proof and both exact native subjects across optimization modes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    opts = parser.parse_args()
    template = json.loads((HERE / "count.body.json").read_bytes())["canonicalBody"].strip()
    proof = subprocess.check_output([opts.lean, "-DwarningAsError=true", HERE / "Tree.lean"],
                                    text=True, timeout=60).splitlines()
    assert len(proof) == 5 and all("sorryAx" not in line for line in proof)
    runs = {}
    with TemporaryDirectory(prefix="llmlang-p05-tree-") as work:
        try:
            with server(opts.server, Path(work) / "server") as client:
                for name, mutant in (("reference", False), ("wrong_child", True)):
                    package, subject = publish(client, f"p05_{name}", template, mutant)
                    outcomes = {}
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                            "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
                        outcomes[level] = compare(built["artifact"], mutant)
                    assert outcomes[0] == outcomes[3]
                    runs[name] = {"subject": subject, "native": outcomes}
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), HERE / "Tree.lean", HERE / "count.body.json",
               HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy", TESTS / "mcp_e2e.py",
               TESTS / "c_import_target.py", TESTS / "c_pointer_target.py")
    print(json.dumps({"python": platform.python_version(), "architecture": platform.machine(), "proof": proof,
                      "tools_sha256": {key: fingerprint(path) for key, path in vars(opts).items()},
                      "source_sha256": {str(path.relative_to(ROOT)): fingerprint(path) for path in sources},
                      "runs": runs}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
