"""Check native Dafny P03 range sorting, every prefix, and the exact duplicate-write control."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
from itertools import product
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

SIGNATURE = "(data: CMutPtr<I32>, start: I64, len: I64, budget: I64) -> I64"
SWAP = "*c_offset(data, best) = left;"


def fingerprint(path):
    """Hash an exact source or tool."""
    return sha256(path.read_bytes()).hexdigest()


def corpus():
    """Enumerate small arrays and two larger patterns with exact I32 extrema."""
    for size in range(7):
        yield from product((-1, 0, 1), repeat=size)
    low, high = -(2 ** 31), 2 ** 31 - 1
    yield (high, low, 0, high, low, 1, -1, 0)
    yield tuple(range(15, -1, -1))


def cases():
    """Test all subranges and observe every selection-pass prefix from the same entry state."""
    for values in corpus():
        for start in range(len(values) + 1):
            for limit in range(start, len(values) + 1):
                for budget in range(limit - start + 1):
                    yield values, start, limit, budget


def publish(client, name, source):
    """Record the exact typed body and raw-memory premise."""
    work = client.call("create_package", {"name": name, "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "p03", [
        VERSION, PLAIN, function("sort_range", SIGNATURE, source), *binding("sort_range", exported=True),
    ]))
    impl = edited["identities"]["sort_range"]
    row = read_object(client, f"llmlang://workspace/{edited['workspace_id']}/object/functions/{impl}")
    assert row["row"]["canonical_body"] == source
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    boundary, = report["primitive_boundaries"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and boundary["status"] == "ASSUMED"
    assert boundary["primitive"] == "unsafe_source" and boundary["implementation_hash"] == impl
    committed = client.call("commit_workspace", scope(edited))
    return committed, {"identities": edited["identities"], "subject_sha256": row["content_hash"],
                       "status": report["status"], "boundary": boundary}


def compare(path, faulty):
    """Check the frame, ordering and original multiplicity separately at every prefix."""
    native = ctypes.CDLL(path).llmlang_c_sort_range
    native.argtypes = ctypes.POINTER(ctypes.c_int32), ctypes.c_int64, ctypes.c_int64, ctypes.c_int64
    native.restype = ctypes.c_int64
    counts, digest = Counter(), sha256()
    first = None
    for entry, start, end, budget in cases():
        length = end - start
        buffer = (ctypes.c_int32 * len(entry))(*entry) if entry else None
        progress = native(buffer, start, length, budget)
        assert progress == budget
        result = tuple(buffer) if buffer is not None else ()
        wanted = sorted(entry[start:end])
        cut = start + progress
        observed = result[start:end]
        order = all(left <= right for left, right in zip(result[start:cut], result[start + 1:cut]))
        separates = not (start < cut < end) or result[cut - 1] <= min(result[cut:end])
        preserved = sorted(observed) == wanted
        assert result[:start] == entry[:start] and result[end:] == entry[end:]
        assert order and separates
        whole = progress == length
        if not faulty:
            assert list(result[start:cut]) == wanted[:progress] and preserved
        if whole:
            assert list(observed) == sorted(observed)
        if not preserved and first is None:
            first = {"entry": entry, "start": start, "length": length, "passes": budget,
                     "observed": result, "correct_range": wanted}
        counts["executions"] += 1
        counts["complete"] += whole
        counts["proper_prefix"] += not whole
        counts["multiplicity_failures"] += not preserved
        counts["complete_multiplicity_failures"] += whole and not preserved
        digest.update(struct.pack(f">4I{len(result)}i", len(result), start, end, progress, *result))
    assert bool(counts["complete_multiplicity_failures"]) == faulty
    return {"counts": dict(counts), "first_fault": first, "result_sha256": digest.hexdigest()}


def main():
    """Check the abstract invariant and both native source variants at O0 and O3."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    original = json.loads((HERE / "sort.body.json").read_bytes())["canonicalBody"].strip()
    assert original.count(SWAP) == 1
    proof = subprocess.check_output([args.lean, "-DwarningAsError=true", HERE / "Range.lean"],
                                    text=True, timeout=60).splitlines()
    assert len(proof) == 6 and all("sorryAx" not in line for line in proof)
    variants = {"reference": original, "duplicate_write": original.replace(SWAP, "*c_offset(data, best) = right;")}
    runs = {}
    with TemporaryDirectory(prefix="llmlang-p03-sort-") as work:
        try:
            with server(args.server, Path(work) / "server") as client:
                for name, source in variants.items():
                    published, subject = publish(client, f"p03_{name}", source)
                    levels = {}
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                            "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
                        levels[level] = compare(built["artifact"], name == "duplicate_write")
                    assert levels[0] == levels[3]
                    runs[name] = {"native": levels, "subject": subject}
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), HERE / "Range.lean", HERE / "sort.body.json",
               HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy", TESTS / "mcp_e2e.py",
               TESTS / "c_import_target.py", TESTS / "c_pointer_target.py")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(), "proof": proof,
                      "binary_sha256": {k: fingerprint(p) for k, p in vars(args).items()},
                      "source_sha256": {str(p.relative_to(ROOT)): fingerprint(p) for p in sources},
                      "variants": runs}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
