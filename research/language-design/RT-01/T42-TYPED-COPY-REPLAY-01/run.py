"""Bind a real Toolchain copy subject to the T42 source model and physical controls."""

import argparse
import ctypes as c
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import shutil
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MCP = ROOT / "draft/build/server/tests"
MODEL = HERE.parent / "T42-RANGE-COPY-QUALIFICATION-01/Copy.lean"
CALL = "(dst: CMutPtr<U8>, src: CConstPtr<U8>, n: U64)"
MAPPING = {
    "version": "llmlang-t42-pointer-walk/1",
    "profile": "linux-x86_64",
    "requires": ["nonwrapping-end-addresses", "valid-stable-readable-range", "exclusive-writable-disjoint-range"],
    "observations": ["read-next-source", "write-next-destination", "borrowed-frame", "termination"],
}

sys.path.insert(0, str(MCP))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(path):
    """Pin a file byte for byte."""
    return sha256(path.read_bytes()).hexdigest()


def canonical(value):
    """Encode the structured candidate binding independently of JSON field order."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def receipt(subject):
    """Bind proof sources to the exact inspected subject and observation scope."""
    return canonical({"subject": subject, "proof_model_sha256": digest(MODEL),
                      "proof_adapter_sha256": digest(HERE / "Trace.lean")})


def controls(reference, shifted):
    """Check that a saved receipt fails each changed scope independently."""
    current = receipt(reference)
    differing = {
        "shifted_body": shifted,
        "different_signature": reference | {"signature_hash": "different"},
        "different_contract": reference | {"provided_contract_hash": "different"},
        "different_profile": reference | {"profile": {"profile": "different"}},
        "order_erased": reference | {"scope": MAPPING | {"observations": ["borrowed-frame", "termination"]}},
    }
    denied = {name: receipt(candidate) != current for name, candidate in differing.items()}
    assert all(denied.values())
    return denied


def lean_check(lean, work):
    """Check the proof over the same mathematical memory and access model."""
    work.mkdir()
    shutil.copyfile(MODEL, work / "Copy.lean")
    shutil.copyfile(HERE / "Trace.lean", work / "Trace.lean")
    env = os.environ | {"LEAN_PATH": str(work)}
    subprocess.run([str(lean), "-DwarningAsError=true", "-o", "Copy.olean", "Copy.lean"],
                   cwd=work, env=env, capture_output=True, check=True, timeout=40)
    result = subprocess.check_output([str(lean), "-DwarningAsError=true", "Trace.lean"],
                                     cwd=work, env=env, text=True, timeout=40).splitlines()
    assert len(result) == 6 and all("sorryAx" not in row and "native_decide" not in row for row in result)
    return result


def author(client, name, stored_body, shift):
    """Publish the Unit-returning core with a separate status-returning C ABI adapter."""
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    probe = f"{{ unsafe {{ {name}::copy(dst, src, n); }} 0i32 }}"
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "typed-copy", [
        VERSION, PLAIN, function("copy", CALL + " -> Unit", stored_body), *binding("copy"),
        function("probe", CALL + " -> I32", probe), *binding("probe", exported=True),
    ]))
    identity = edited["identities"]["copy"]
    scope_uri = f"llmlang://workspace/{workspace_id}/object"
    row = read_object(client, f"{scope_uri}/functions/{identity}")
    assert row["row"]["canonical_body"] == stored_body, row
    signature = row["row"]["function_signature_hash"]
    typed = read_object(client, f"{scope_uri}/function_signatures/{signature}")["row"]
    assert typed["function_signature_content"] == CALL + " -> Unit", typed
    report = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED"
    primitive, = [item for item in report["primitive_boundaries"] if item["implementation_hash"] == identity]
    assert primitive["status"] == "ASSUMED" and primitive["primitive"] == "unsafe_source"
    published = client.call("commit_workspace", scope(edited))
    manifest = json.loads((Path(published["package_path"]) / "manifest.json").read_text())
    subject = {"impl_hash": identity, "content_hash": row["content_hash"], "signature_hash": signature,
               "signature": typed, "provided_contract_hash": row["row"]["provided_contract_hash"],
               "profile": manifest, "ordered_source": stored_body, "scope": MAPPING, "write_displacement": shift}
    return published, subject, primitive["primitive_contract_hash"]


def native_trials(executable, artifact, shift):
    """Observe separate buffers and a representative real guard-page boundary."""
    loaded = c.CDLL(str(artifact))
    copy = loaded.llmlang_c_probe
    copy.argtypes = [c.POINTER(c.c_uint8), c.POINTER(c.c_uint8), c.c_uint64]
    copy.restype = c.c_int32
    assert copy(None, None, 0) == 0
    rows = []
    for pattern, src, dst, count in product(range(2), range(3), range(3), range(5)):
        initial = [((i * 17 + 13) % 256) if pattern else 0 for i in range(8)]
        target = [(((32 + i) * 17 + 13) % 256) if pattern else 0 for i in range(8)]
        arr_src, arr_dst = (c.c_uint8 * 8)(*initial), (c.c_uint8 * 8)(*target)
        dest_ptr = c.cast(c.byref(arr_dst, dst), c.POINTER(c.c_uint8))
        source_ptr = c.cast(c.byref(arr_src, src), c.POINTER(c.c_uint8))
        result = copy(dest_ptr, source_ptr, count)
        following = target.copy()
        following[dst + shift:dst + shift + count] = initial[src:src + count]
        assert result == 0 and list(arr_src) == initial and list(arr_dst) == following
        correct = target.copy()
        correct[dst:dst + count] = initial[src:src + count]
        rows.append({"case": (pattern, src, dst, count), "dst": list(arr_dst),
                     "src": list(arr_src), "matched_unshifted": list(arr_dst) == correct})
    guard = subprocess.run([str(executable), str(artifact)], capture_output=True, check=False, timeout=15)
    assert guard.returncode == (-signal.SIGSEGV if shift else 0), guard
    return {"cases": rows, "zero_null": True,
            "guarded_process": "SIGSEGV" if shift else "success", "elf_sha256": digest(artifact)}


def main():
    """Run the model proof, actual Toolchain build and native observations for two source bodies."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "lean", "cc"):
        parser.add_argument(tool, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    body = json.loads((HERE / "copy.body.json").read_bytes())["canonicalBody"].strip()
    assert body.count("*out = *input") == 1
    mutated = body.replace("*out = *input", "*c_offset(out, 1i64) = *input")
    observations = {}
    with TemporaryDirectory(prefix="llmlang-t42-copy-") as directory:
        root = Path(directory)
        axioms = lean_check(args.lean, root / "proof")
        guard = root / "guard"
        subprocess.run([str(args.cc), "-std=c17", "-Wall", "-Wextra", "-Werror", "-O2",
                        str(HERE / "guard.c"), "-ldl", "-o", str(guard)], check=True, timeout=30)
        try:
            with server(args.server, root / "state") as client:
                for variant, text, shift in (("reference", body, 0), ("shifted", mutated, 1)):
                    published, subject, runtime_premise = author(client, f"copy_{variant}", text, shift)
                    proof_receipt = receipt(subject)
                    builds = {}
                    for optimize in (False, True):
                        output = client.call("build_package", {
                            "snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                            "artifact_kind": "c_shared", "optimize": optimize,
                        })
                        builds[str(optimize).lower()] = native_trials(guard, Path(output["artifact"]), shift)
                    observations[variant] = {"subject": subject, "premise": runtime_premise,
                                             "subject_and_model_receipt": proof_receipt, "builds": builds}
        finally:
            shutdown_suite_daemons()
    reference = observations["reference"]["subject"]
    alternate = observations["shifted"]["subject"]
    assert reference["signature_hash"] == alternate["signature_hash"]
    assert reference["provided_contract_hash"] == alternate["provided_contract_hash"]
    assert observations["reference"]["subject_and_model_receipt"] != observations["shifted"]["subject_and_model_receipt"]
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(),
        "tools": {name: digest(path) for name, path in vars(args).items()},
        "sources": {str(path.relative_to(ROOT)): digest(path) for path in (
            Path(__file__), HERE / "copy.body.json", HERE / "Trace.lean", HERE / "guard.c", MODEL,
            MCP / "c_import_target.py",
        )}, "axioms": axioms, "observations": observations,
        "stale_subject_controls": controls(reference, alternate),
    }, indent=2))


if __name__ == "__main__":
    main()
