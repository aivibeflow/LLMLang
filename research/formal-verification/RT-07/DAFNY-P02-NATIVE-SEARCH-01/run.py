"""Check Dafny P02's complete search criterion against one typed LLMLang production body."""

import argparse
import ctypes
from hashlib import sha256
from itertools import combinations_with_replacement
import json
import os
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

SIGNATURE = "(data: CConstPtr<I32>, len: I64, key: I32) -> I64"


def source_digest(path):
    """Bind the exact fixture and solver tool bytes."""
    return sha256(path.read_bytes()).hexdigest()


def vectors():
    """Cover all duplicates and small arrays, plus large lengths and I32 extremes."""
    for length in range(9):
        for entries in combinations_with_replacement((-3, -1, 0, 1, 3), length):
            for key in range(-4, 5):
                yield entries, key
    for length in (15, 16, 31, 32, 63, 64, 127, 128, 255, 256, 511, 512, 1023, 1024):
        entries = tuple(index * 2 for index in range(length))
        for key in (-1, 0, 1, length - 1, length, length * 2 - 2, length * 2 - 1, length * 2):
            yield entries, key
    entries = (-(2 ** 31), -(2 ** 31), -1, 0, 2 ** 31 - 1, 2 ** 31 - 1)
    for key in (-(2 ** 31), -(2 ** 31) + 1, -1, 0, 1, 2 ** 31 - 2, 2 ** 31 - 1):
        yield entries, key


def checked_model(lean, temp, inputs):
    """Compile the exact theorem and execute its loop model on the native corpus."""
    model = HERE / "Search.lean"
    command = [str(lean), "-DwarningAsError=true", "--root=" + str(HERE)]
    checked = subprocess.check_output([*command, "-o", str(temp / "Search.olean"), str(model)],
                                      text=True, timeout=60).splitlines()
    assert len(checked) == 4 and all("sorryAx" not in line for line in checked), checked
    rows = "".join(" ".join(map(str, (key, *entries))) + "\n" for entries, key in inputs)
    result = subprocess.run([*command, "--run", str(HERE / "Evaluate.lean")], input=rows, check=True,
                            env={**os.environ, "LEAN_PATH": str(temp)}, timeout=60,
                            text=True, capture_output=True)
    outputs = [int(line) for line in result.stdout.splitlines()]
    assert not result.stderr and len(outputs) == len(inputs)
    return {"checked": checked, "inputs_sha256": sha256(rows.encode()).hexdigest()}, outputs


def publish(client, name, body):
    """Preserve the exact typed subject and the raw pointer admission premise."""
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "p02", [
        VERSION, PLAIN, function("search", SIGNATURE, body), *binding("search", exported=True),
    ]))
    implementation = authored["identities"]["search"]
    source = read_object(client, f"llmlang://workspace/{authored['workspace_id']}/object/functions/{implementation}")
    assert source["row"]["canonical_body"] == body
    report = client.call("verify_workspace", scope(authored))["report"]["report"]
    boundary, = report["primitive_boundaries"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and boundary["status"] == "ASSUMED"
    assert boundary["primitive"] == "unsafe_source" and boundary["implementation_hash"] == implementation
    published = client.call("commit_workspace", scope(authored))
    return published, {"identities": authored["identities"], "subject_sha256": source["content_hash"],
                       "status": report["status"], "boundary": boundary}


def admissible(values, key, index):
    """Test the full postcondition with an independent linear membership oracle."""
    if index == -1:
        return key not in values
    return 0 <= index < len(values) and values[index] == key


def compare(path, vectors, model, variant):
    """Check selected result indices, full semantic postconditions and the read-only frame."""
    native = ctypes.CDLL(path).llmlang_c_search
    native.argtypes = ctypes.POINTER(ctypes.c_int32), ctypes.c_int64, ctypes.c_int32
    native.restype = ctypes.c_int64
    digests, rejected, first = sha256(), 0, None
    for (values, key), expected in zip(vectors, model, strict=True):
        assert admissible(values, key, expected)
        data = (ctypes.c_int32 * len(values))(*values) if values else None
        index = native(data, len(values), key)
        assert data is None or tuple(data) == values, (values, key, index)
        digests.update(struct.pack(">q", index))
        if variant == "reference":
            assert index == expected, (values, key, index, expected)
        if not admissible(values, key, index):
            rejected += 1
            if first is None:
                first = {"values": values, "key": key, "observed": index, "model": expected}
    assert bool(rejected) == (variant == "discard_lower")
    return {"executions": len(model), "contract_failures": rejected, "first": first,
            "outputs_sha256": digests.hexdigest()}


def nondecreasing_control(path):
    """Observe the exact Dafny lower-step fault on a singleton in a bounded subprocess."""
    invocation = """
import ctypes, sys
fn = ctypes.CDLL(sys.argv[1]).llmlang_c_search
fn.argtypes = ctypes.POINTER(ctypes.c_int32), ctypes.c_int64, ctypes.c_int32
fn.restype = ctypes.c_int64
values = (ctypes.c_int32 * 1)(1)
print("entering-native", flush=True)
fn(values, 1, 2)
"""
    try:
        result = subprocess.run((sys.executable, "-B", "-c", invocation, path), capture_output=True, timeout=1)
    except subprocess.TimeoutExpired as error:
        assert error.stdout == b"entering-native\n" and not error.stderr
        return {"values": [1], "key": 2, "termination": "deadline-after-native-entry", "deadline_ms": 1000}
    raise AssertionError(result)


def main():
    """Exercise the exact source, scope, machine proof model and mutation pair."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "lean"):
        parser.add_argument(tool, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    inputs = list(vectors())
    original = json.loads((HERE / "search.body.json").read_bytes())["canonicalBody"].strip()
    correct = "lo = middle + 1i64;"
    assert original.count(correct) == 1
    variants = {"reference": original, "discard_lower": original.replace(correct, "lo = hi;"),
                "stalled_lower": original.replace(correct, "lo = middle;")}
    output = {}
    with TemporaryDirectory(prefix="llmlang-p02-search-") as work:
        scratch = Path(work)
        model, expected = checked_model(args.lean, scratch, inputs)
        try:
            with server(args.server, scratch / "server") as client:
                for name, body in variants.items():
                    package, subject = publish(client, f"p02_{name}", body)
                    results = {}
                    for level in (0, 3):
                        built = client.call("build_package", {
                            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                            "artifact_kind": "c_shared", "optimize": level != 0,
                        })
                        path = built["artifact"]
                        results[level] = (nondecreasing_control(path) if name == "stalled_lower"
                                          else compare(path, inputs, expected, name))
                    assert results[0] == results[3]
                    output[name] = {"subject": subject, "native": results}
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), HERE / "Search.lean", HERE / "Evaluate.lean", HERE / "search.body.json",
               HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy", TESTS / "mcp_e2e.py", TESTS / "c_import_target.py",
               TESTS / "c_pointer_target.py")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(),
                      "tools_sha256": {key: source_digest(path) for key, path in vars(args).items()},
                      "source_sha256": {str(path.relative_to(ROOT)): source_digest(path) for path in sources},
                      "model": model, "cases": output}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
