"""Check a typed Dafny P04 native link update and distinct reciprocity/frame controls."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
from itertools import permutations, product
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

SIGNATURE = "(arena: CMutPtr<I64>, left: I64, right: I64, unrelated: I64) -> I32"
REVERSE_WRITE = "*c_offset(arena, right * 2i64) = left;"
REMOVE_UNRELATED = """{
        let next = *c_offset(arena, unrelated * 2i64 + 1i64);
        if next >= 0i64 {
            *c_offset(arena, unrelated * 2i64 + 1i64) = -1i64;
            *c_offset(arena, next * 2i64) = -1i64;
        }
        }"""


def hash_source(path):
    """Identify the captured input source or pinned executable."""
    return sha256(path.read_bytes()).hexdigest()


def vectors():
    """Enumerate each globally reciprocal arena and all ordered legal endpoints and frame roles."""
    for length in (3, 4, 5):
        for successors in product(range(-1, length), repeat=length):
            selected = [item for item in successors if item >= 0]
            if len(set(selected)) != len(selected):
                continue
            for left, right, unrelated in permutations(range(length), 3):
                if successors[left] == -1 and right not in selected:
                    yield successors, left, right, unrelated


def words(successors):
    """Project a directed adjacency relation to the previous/next fields of each vertex."""
    previous = {target: current for current, target in enumerate(successors) if target >= 0}
    return tuple(word for i, next in enumerate(successors) for word in (previous.get(i, -1), next))


def reciprocal(values):
    """Check both implications directly on the flat observation."""
    length = len(values) // 2
    for node in range(length):
        previous, following = values[2 * node:2 * node + 2]
        if previous != -1 and (not 0 <= previous < length or values[2 * previous + 1] != node):
            return False
        if following != -1 and (not 0 <= following < length or values[2 * following] != node):
            return False
    return True


def publish(client, name, body):
    """Retain exact source and the scoped unsafe-source disposition for the native entry."""
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "p04", [
        VERSION, PLAIN, function("connect", SIGNATURE, body), *binding("connect", exported=True),
    ]))
    implementation = edited["identities"]["connect"]
    row = read_object(client, f"llmlang://workspace/{edited['workspace_id']}/object/functions/{implementation}")
    assert row["row"]["canonical_body"] == body
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    boundary, = report["primitive_boundaries"]
    assert boundary["implementation_hash"] == implementation and boundary["primitive"] == "unsafe_source"
    assert report["status"] == "ASSUMPTIONS_RECORDED" and boundary["status"] == "ASSUMED"
    package = client.call("commit_workspace", scope(edited))
    return package, {"identities": edited["identities"], "source_sha256": row["content_hash"],
                     "status": report["status"], "boundary": boundary}


def expected_mutant(before, directed, left, right, unrelated, variant):
    """Model both faults independently of the required graph update."""
    if variant == "unilateral":
        predicted = list(before)
        predicted[2 * left + 1] = right
        return tuple(predicted)
    if variant == "delete_unrelated":
        directed[unrelated] = -1
    return words(directed)


def compare(path, variant):
    """Compare every field and separately count reverse-link and frame violations."""
    native = ctypes.CDLL(path).llmlang_c_connect
    native.argtypes = ctypes.POINTER(ctypes.c_int64), ctypes.c_int64, ctypes.c_int64, ctypes.c_int64
    native.restype = ctypes.c_int32
    digest = sha256()
    counts = Counter()
    first = None
    for successors, left, right, unrelated in vectors():
        before = words(successors)
        assert reciprocal(before)
        directed = list(successors)
        directed[left] = right
        wanted = words(directed)
        assert reciprocal(wanted)
        frame = set(range(len(before))) - {2 * left + 1, 2 * right}
        assert all(wanted[i] == before[i] for i in frame)
        data = (ctypes.c_int64 * len(before))(*before)
        assert native(data, left, right, unrelated) == 0
        actual = tuple(data)
        assert actual == expected_mutant(before, directed, left, right, unrelated, variant)
        wrong = actual != wanted
        bad_links = not reciprocal(actual)
        bad_frame = any(actual[i] != before[i] for i in frame)
        endpoint_error = actual[2 * left + 1] != right or actual[2 * right] != left
        counts["cases"] += 1
        counts[f"cases_len_{len(successors)}"] += 1
        counts["exact_result_failures"] += wrong
        counts["reciprocity_failures"] += bad_links
        counts["frame_failures"] += bad_frame
        counts["endpoint_failures"] += endpoint_error
        if wrong and first is None:
            first = {"initial": before, "left": left, "right": right, "unrelated": unrelated,
                     "expected": wanted, "observed": actual}
        digest.update(struct.pack(f">{len(actual)}q", *actual))
    if variant == "reference":
        assert first is None
    elif variant == "unilateral":
        assert counts["reciprocity_failures"] == counts["endpoint_failures"] == counts["cases"]
        assert counts["frame_failures"] == 0
    else:
        assert counts["frame_failures"] == counts["exact_result_failures"] > 0
        assert counts["reciprocity_failures"] == counts["endpoint_failures"] == 0
    return {"counts": dict(counts), "first_failure": first, "result_words_sha256": digest.hexdigest()}


def main():
    """Build and check three exact source variants and the parameterized Lean model."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    opts = parser.parse_args()
    raw = json.loads((HERE / "connect.body.json").read_bytes())["canonicalBody"].strip()
    assert raw.count(REVERSE_WRITE) == 1
    variants = {"reference": raw, "unilateral": raw.replace("        " + REVERSE_WRITE + "\n", ""),
                "delete_unrelated": raw.replace(REVERSE_WRITE, REVERSE_WRITE + "\n        " + REMOVE_UNRELATED)}
    proof = subprocess.check_output([opts.lean, "-DwarningAsError=true", HERE / "Links.lean"],
                                    text=True, timeout=60).splitlines()
    assert len(proof) == 6 and all("sorryAx" not in line for line in proof)
    values = {}
    with TemporaryDirectory(prefix="llmlang-p04-link-") as temp:
        try:
            with server(opts.server, Path(temp) / "server") as client:
                for label, body in variants.items():
                    package, subject = publish(client, f"p04_{label}", body)
                    observed = {}
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                            "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
                        observed[level] = compare(built["artifact"], label)
                    assert observed[0] == observed[3]
                    values[label] = {"subject": subject, "native": observed}
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), HERE / "connect.body.json", HERE / "Links.lean",
               HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy", TESTS / "mcp_e2e.py",
               TESTS / "c_import_target.py", TESTS / "c_pointer_target.py")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(),
                      "tools_sha256": {key: hash_source(path) for key, path in vars(opts).items()},
                      "source_sha256": {str(path.relative_to(ROOT)): hash_source(path) for path in sources},
                      "proof": proof, "variants": values}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
