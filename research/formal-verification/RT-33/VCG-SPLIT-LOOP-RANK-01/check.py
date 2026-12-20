"""Capture the selected production lazy-split obligations or ordinary refusal."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODIES_PATH.read_bytes()).items()}
TESTS = "draft/build/server/tests"
ORIGIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
Z3 = "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"
PRED = "splits_slice(value, predicate)"


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def new_wires(directory, offsets):
    slices = (path.read_bytes()[offsets.get(path, 0):] for path in directory.iterdir())
    wires = []
    for written in slices:
        for query in written.split(b"(reset)\n")[1:]:
            match = re.search(rb"^(?:\(set-option :[^\n]+\)\n)*\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n", query,
                              re.MULTILINE | re.DOTALL)
            if match:
                wires.append(match[1].decode())
    return wires


def test_case(client, streams, label):
    """Author fixed bodies through the same contracts and observe selected checks."""
    from mcp_e2e import apply_request, read_object, scope
    from stdlib_io_packages import next_declarations, split_declarations

    package = "stdlib"
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    applied = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "source", [
            {"op": "set_version", "version": label.replace("_","-"), "expected_version": None},
            *next_declarations(), *split_declarations(BODIES[label]),
        ]))
    implementation = applied["identities"]["split"]
    contract = applied["identities"]["split_contract"]
    address = {"workspace_id": workspace["workspace_id"]}
    resolved = client.call("inspect_spg", address)["tables"]["functions"][implementation]
    assert resolved["canonicalBody"] == BODIES[label] and resolved["providedContractHash"] == contract
    offsets = {path: path.stat().st_size for path in streams.iterdir()}
    request = scope(applied)
    preview = client.call("verify_workspace", request)
    report = preview["report"]["report"]
    relevant = [row for row in report.get("sequence_checks", []) if row["predicate"] == PRED]
    wires = [wire for wire in new_wires(streams, offsets) if "(declare-const matched Bool)" in wire]

    runs = []
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    for run_id in preview.get("run_ids", []):
        this = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{this['obligation_hash']}")["row"]
        if obligation.get("caller_impl_hash") == implementation:
            runs.append({"status": this["status"], "obligation": obligation, "certificate": this.get("certificate")})

    positive = label == "reference"
    result = client.call("commit_workspace", request, succeeds=positive)
    if not positive:
        assert result["code"] == "VerificationFailed", (label, result)
    assert preview["report"]["ok"] == positive
    if label != "unsupported":
        wire, = wires
        assert {row["kind"] for row in relevant} == {"body_conformance", "public_refinement"}
        for row in relevant:
            assert row["implementation_hash"] == implementation
            assert row["status"] == ("VERIFIED" if positive else "UNKNOWN")
            assert "checked_certificate" not in row
            if not positive:
                assert row["reason"] == "a verification condition has a countermodel"
    else:
        assert not wires and not relevant and report["status"] == "UNSUPPORTED", report
        wire = None
    return {"source": resolved["canonicalBody"], "implementation": implementation, "contract": contract,
            "status": report["status"], "public_disposition": "published" if positive else result["code"],
            "sequence_rows": [{key: value for key, value in row.items() if key != "solver"} for row in relevant],
            "obligation_rows": sorted(runs, key=lambda item: item["obligation"]["kind"]),
            "assertions": wire,
            "unsupported": report.get("unsupported", [])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    pins = (f"{TESTS}/native_build_e2e.py", f"{TESTS}/package_certificates_target.py",
            f"{TESTS}/mcp_e2e.py", "draft/build/server/stdlib_io_packages.py",
            "draft/src/server/sequence_proof.rs", "draft/src/server/boolean_certificates.rs")
    fingerprints = {}
    for path in pins:
        frozen = subprocess.check_output(["git", "-C", args.checkout, "show", f'{PLAN["baseline"]}:{path}'])
        assert frozen == (args.checkout / path).read_bytes()
        fingerprints[path] = sha256(frozen).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", ORIGIN, PLAN["baseline"],
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert digest(args.server) == SERVER and digest(Path(os.environ["Z3"])) == Z3
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import SPLIT_BODY
    assert SPLIT_BODY == BODIES["reference"]
    with TemporaryDirectory(prefix="llmlang-first-byte-combined-") as directory:
        scratch = Path(directory)
        proxy, streams = traced_z3(scratch)
        try:
            with patch.dict(os.environ, Z3=str(proxy)), server(args.server, scratch / "catalog") as client:
                observed = {label: test_case(client, streams, label) for label in PLAN["cases"]}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "source_sha256": fingerprints, "server_sha256": SERVER,
                      "z3_sha256": Z3, "protocol_sha256": digest(HERE / "protocol.json"),
                      "bodies_sha256": digest(BODIES_PATH), "runner_sha256": digest(Path(__file__)),
                      "python": platform.python_version(), "ordinary": observed}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
