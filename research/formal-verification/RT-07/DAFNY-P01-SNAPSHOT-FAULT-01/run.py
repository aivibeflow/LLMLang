"""Replay the exact Dafny shifted-destination mutation through typed LLMLang."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(data: CMutPtr<U8>, saved: CMutPtr<U8>, src: I64, dst: I64, n: I64) -> I32"
TARGET = "*c_offset(data, dst + i)"


def digest(path):
    """Hash the exact source or Toolchain binary used by the receipt."""
    return sha256(path.read_bytes()).hexdigest()


def inputs():
    """Enumerate all legal ranges over four patterns, including the Dafny witness."""
    arrays = ([8, 1, 0], [0] * 8, list(range(8)), [(i * 89 + 19) % 256 for i in range(8)])
    for pattern in arrays:
        for src, dst, count in product(range(len(pattern) + 1), repeat=3):
            if max(src, dst) + count <= len(pattern):
                yield pattern, src, dst, count


def publish(client, name, source):
    """Bind the typed two-phase copy and its exact raw-pointer assumption."""
    work = client.call("create_package", {"name": name, "language_version": EDITION})
    authored = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "p01-snapshot", [
        VERSION, PLAIN, function("copy", SIGNATURE, source), *binding("copy", exported=True),
    ]))
    impl = authored["identities"]["copy"]
    obj = read_object(client, f"llmlang://workspace/{authored['workspace_id']}/object/functions/{impl}")
    assert obj["row"]["canonical_body"] == source
    report = client.call("verify_workspace", scope(authored))["report"]["report"]
    boundary, = report["primitive_boundaries"]
    assert boundary["implementation_hash"] == impl and boundary["primitive"] == "unsafe_source"
    assert report["status"] == "ASSUMPTIONS_RECORDED" and boundary["status"] == "ASSUMED"
    published = client.call("commit_workspace", scope(authored))
    return published, {"identities": authored["identities"], "body_sha256": obj["content_hash"],
                       "status": report["status"], "boundary": boundary}


def compare(artifact, mutant):
    """Check snapshot values, all outside values, scratch writes and the padded tail."""
    native = ctypes.CDLL(artifact).llmlang_c_copy
    native.argtypes = (ctypes.POINTER(ctypes.c_uint8),) * 2 + (ctypes.c_int64,) * 3
    native.restype = ctypes.c_int32
    assert native(None, None, 0, 0, 0) == 0
    counts, outputs, witness = Counter(), sha256(), None
    for logical, src, dst, count in inputs():
        initial = [*logical, 251]
        scratch = [252] * (len(logical) + 1)
        data = (ctypes.c_uint8 * len(initial))(*initial)
        saved = (ctypes.c_uint8 * len(scratch))(*scratch)
        assert native(data, saved, src, dst, count) == 0
        sample = logical[src:src + count]
        assert list(saved) == sample + scratch[count:]
        expected = initial.copy()
        expected[dst:dst + count] = sample
        shift = int(mutant)
        predicted = initial.copy()
        predicted[dst + shift:dst + shift + count] = sample
        observed = list(data)
        assert observed == predicted
        if logical == [8, 1, 0] and (src, dst, count) == (0, 1, 1):
            witness = {"initial": initial, "expected": expected, "observed": observed}
            assert observed == ([8, 1, 8, 251] if mutant else [8, 8, 0, 251])
        counts["cases"] += 1
        counts["wrong_result"] += observed != expected
        counts["destination_failures"] += observed[dst:dst + count] != sample
        counts["frame_failures"] += observed[:dst] != initial[:dst] or observed[dst + count:] != initial[dst + count:]
        counts["padding_changed"] += observed[-1] != initial[-1]
        outputs.update(bytes((len(logical), src, dst, count, *initial, *observed, *saved)))
    assert witness and bool(counts["wrong_result"]) == mutant
    return {"counts": dict(counts), "dafny_input": witness, "null_empty": True, "output_sha256": outputs.hexdigest()}


def main():
    """Compare exact source subjects through verification, publication and two native builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    source = json.loads((HERE / "copy.body.json").read_bytes())["canonicalBody"].strip()
    assert source.count(TARGET) == 1
    mutants = {"reference": source, "shifted": source.replace(TARGET, "*c_offset(data, dst + i + 1i64)")}
    results = {}
    with TemporaryDirectory(prefix="llmlang-p01-snapshot-") as work:
        try:
            with server(args.server, Path(work) / "server") as client:
                for name, body in mutants.items():
                    package, subject = publish(client, f"p01_snapshot_{name}", body)
                    outcomes = {}
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                            "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
                        outcomes[level] = compare(built["artifact"], name == "shifted")
                    assert outcomes[0] == outcomes[3]
                    results[name] = {"subject": subject, "native": outcomes}
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), HERE / "copy.body.json", HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy",
               TESTS / "mcp_e2e.py", TESTS / "c_import_target.py", TESTS / "c_pointer_target.py")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(),
                      "server_sha256": digest(args.server),
                      "source_sha256": {str(p.relative_to(ROOT)): digest(p) for p in sources},
                      "variants": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
