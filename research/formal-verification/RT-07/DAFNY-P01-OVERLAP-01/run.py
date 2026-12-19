"""Check native overlap-safe LLMLang copy and the Dafny P01 observation boundary."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T42 = ROOT / "research/language-design/RT-01/T42-TYPED-COPY-REPLAY-01"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(data: CMutPtr<U8>, dst: I64, src: I64, n: I64)"


def digest(file):
    """Bind exact sources and built packages used by each observation."""
    return sha256(file.read_bytes()).hexdigest()


def publish(client, name, body):
    """Retain the typed unsafe body as a conditional source subject."""
    work = client.call("create_package", {"name": name, "language_version": EDITION})
    adapter = f"{{ unsafe {{ {name}::copy(data, dst, src, n); }} 0i32 }}"
    changed = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "p01", [
        VERSION, PLAIN, function("copy", SIGNATURE + " -> Unit", body), *binding("copy"),
        function("probe", SIGNATURE + " -> I32", adapter), *binding("probe", exported=True),
    ]))
    impl = changed["identities"]["copy"]
    row = read_object(client, f"llmlang://workspace/{changed['workspace_id']}/object/functions/{impl}")
    assert row["row"]["canonical_body"] == body
    report = client.call("verify_workspace", scope(changed))["report"]["report"]
    guard, = [entry for entry in report["primitive_boundaries"] if entry["implementation_hash"] == impl]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and guard["status"] == "ASSUMED"
    output = client.call("commit_workspace", scope(changed))
    return output, {"row": row["row"], "assumption": guard["primitive_contract_hash"], "verdict": report["status"]}


def vector_inputs():
    """Enumerate buffers with equal and distinct values and every legal pair of subranges."""
    patterns = ([0] * 8, list(range(8)), [(i * 89 + 19) % 256 for i in range(8)])
    for pattern, dst, src, count in product(range(len(patterns)), range(9), range(9), range(9)):
        if max(dst, src) + count <= 8:
            yield pattern, list(patterns[pattern]), dst, src, count


def compare(path, mutant):
    """Check snapshot semantics, outside bytes and the deliberately forward-only fault."""
    native = ctypes.CDLL(str(path)).llmlang_c_probe
    native.argtypes = [ctypes.POINTER(ctypes.c_uint8), ctypes.c_int64, ctypes.c_int64, ctypes.c_int64]
    native.restype = ctypes.c_int32
    vector_count = fault_count = unsafe_early = 0
    first = None
    outputs = sha256()
    assert native(None, 0, 0, 0) == 0
    for pattern, before, dst, src, count in vector_inputs():
        vector_count += 1
        expected = before.copy()
        expected[dst:dst + count] = before[src:src + count]
        array = (ctypes.c_uint8 * 8)(*before)
        assert native(array, dst, src, count) == 0
        actual = list(array)
        assert actual[:dst] == before[:dst] and actual[dst + count:] == before[dst + count:]
        predicted = before.copy()
        if mutant:
            for index in range(count):
                predicted[dst + index] = predicted[src + index]
        else:
            predicted = expected
        assert actual == predicted
        outputs.update(bytes((pattern, dst, src, count, *actual)))
        unsafe_early += int(src < dst < src + count)
        if actual != expected:
            fault_count += 1
            if first is None:
                first = {"initial": before, "dst": dst, "src": src, "count": count, "expected": expected, "actual": actual}
    assert (fault_count > 0) == mutant
    return {"cases": vector_count, "right_overlap_cases": unsafe_early, "wrong_value_cases": fault_count,
            "first_fault": first, "output_sha256": outputs.hexdigest()}


def main():
    """Bind exact checker, source and native witness outputs across both optimizations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "lean"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    original = json.loads((HERE / "copy.body.json").read_bytes())["canonicalBody"].strip()
    assert original.count("if dst > src") == 1
    wrong = original.replace("if dst > src", "if dst > src && false")
    lean = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(HERE / "Overlap.lean")],
                                   text=True, timeout=40).splitlines()
    assert len(lean) == 7 and all("sorryAx" not in result for result in lean)
    builds = {}
    with TemporaryDirectory(prefix="llmlang-p01-overlap-") as scratch:
        try:
            with server(args.server, Path(scratch) / "server") as client:
                for name, source in (("reference", original), ("forward", wrong)):
                    output, subject = publish(client, f"p01_{name}", source)
                    builds[name] = {"subject": subject, "native": {}}
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": output["snapshot_id"],
                                                              "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                              "optimize": level != 0})
                        builds[name]["native"][level] = compare(Path(built["artifact"]), name == "forward")
                    assert builds[name]["native"][0] == builds[name]["native"][3]
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "model": lean,
        "tools_sha256": {key: digest(path) for key, path in vars(args).items()},
        "source_sha256": {path.relative_to(ROOT).as_posix(): digest(path) for path in (Path(__file__), HERE / "Overlap.lean",
                           HERE / "copy.body.json", HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy",
                           T42 / "copy.body.json")}, "runs": builds,
    }, indent=2))


if __name__ == "__main__":
    main()
