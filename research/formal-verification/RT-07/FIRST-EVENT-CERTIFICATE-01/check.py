"""Collect ordinary first-event certificates, stored source and native witnesses."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL_PATH = HERE / "protocol.json"
P = json.loads(PROTOCOL_PATH.read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
TEMPLATE = HERE / "observer.rs.in"
TESTS = "draft/build/server/tests"
SEQ = "draft/src/server/sequence_proof.rs"
BOOL = "draft/src/server/boolean_certificates.rs"
ALETHE = "draft/src/server/proof_certificates.rs"
ZIP = "research/formal-verification/RT-07/ZIP-BOOLEAN-CERTIFICATE-01/check.py"
FORMAT = "llmlang-bool-enumeration/v1"
PREDICATE = "first_iterator_event(value)"
PROFILE = "2.5.8.1.1"
PINS = {"server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
        "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
        "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"}
POSITIVE = ("reference", "rename")


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def key(semantics, wire):
    material = json.dumps([FORMAT, *semantics, wire], separators=(",", ":")).encode()
    return sha256(material).hexdigest()


def native(client, package, rustc, scratch):
    """Observe the actual generic Rust export with a move-only item and a nonfused iterator."""
    cases = ((1, 2, 0, 0, 1), (1, 2, 0, 9, 1), (1, 2, 7, 0, 1), (1, 2, 7, 9, 1))
    result = {}
    source = scratch / "iterator.rs"
    executable = scratch / "iterator"
    for mode, optimize in (("O0", False), ("O3", True)):
        library = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                                "optimize": optimize})
        assert library["verification_status"] == "unchecked"
        archive = Path(library["artifact"])
        source.write_text(TEMPLATE.read_text().replace("{{EXPORT}}", library["exports"]["stdlib.next"]))
        try:
            subprocess.run([rustc, "--edition=2021", "--extern", f"llmlang_native={archive}", source, "-o", executable],
                           check=True, capture_output=True, timeout=30)
            captured = subprocess.run([executable], check=True, text=True, capture_output=True, timeout=15)
            assert not captured.stderr
            actual = [tuple(map(int, line.split())) for line in captured.stdout.splitlines()]
            assert tuple(actual) == cases, (mode, actual)
            result[mode] = {"rows": actual, "archive_sha256": digest(archive), "observer_sha256": digest(executable),
                                                        "archive_bytes": archive.stat().st_size, "observer_bytes": executable.stat().st_size,
                            "harness_sha256": digest(source), "status": library["verification_status"]}
        finally:
            archive.unlink(missing_ok=True)
            executable.unlink(missing_ok=True)
    return result


def proof_rows(verification, implementation):
    rows = [row for row in verification["report"]["report"].get("sequence_checks", [])
            if row["predicate"] == PREDICATE and row["implementation_hash"] == implementation]
    return rows


def author(client, name, new_wires, logs):
    from mcp_e2e import apply_request, read_object, scope
    from stdlib_io_packages import next_declarations

    work = client.call("create_package", {"name": "stdlib", "language_version": PROFILE})
    version = "event-" + name
    applied = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "next", [
        {"op": "set_version", "version": version, "expected_version": None},
        *next_declarations(BODIES[name]),
    ]))
    ids = applied["identities"]
    implementation = ids["next"]
    workspace = {"workspace_id": work["workspace_id"]}
    inspected = client.call("inspect_spg", workspace)
    stored = inspected["tables"]["functions"][implementation]
    signature = inspected["tables"]["function_signatures"][stored["functionSignatureHash"]]["functionSignatureContent"]
    assert signature == "<T>(value: MutIterator<T>) -> Option<T>"
    assert stored["canonicalBody"] == BODIES[name] and stored["providedContractHash"] == ids["next_contract"]
    assert inspected["tables"]["interfaces"][ids["next_api"]]["publicContractHash"] == ids["next_contract"]
    rule, = [row for row in inspected["tables"]["contract_rules"].values() if row["contractHash"] == ids["next_contract"]]
    assert rule["kind"] == "ensures" and rule["predicate"]["expression"] == PREDICATE
    manifest = inspected["manifest"]
    semantics = [manifest["language_version"], manifest["language_component_registry_digest"]]
    offsets = {path: path.stat().st_size for path in logs.iterdir()}
    request = scope(applied)
    preview = client.call("verify_workspace", request)
    report = preview["report"]["report"]
    wires = list(new_wires(logs, offsets))
    rows = proof_rows(preview, implementation)
    success = name in POSITIVE
    assert preview["report"]["ok"] == success, report
    if name == "unsupported":
        assert report["status"] == "UNSUPPORTED" and not rows and not wires, report
        wire = None
    else:
        assert {row["kind"] for row in rows} == {"body_conformance", "public_refinement"}
        selected, = [row for row in rows if row["kind"] == "body_conformance"]
        assert selected["solver_check"]
        assert selected["status"] == ("VERIFIED" if success else "UNKNOWN")
        wire, = set(wire for wire in wires if key(semantics, wire) == selected["history_query_digest"])
        assert ("checked_certificate" in selected) == success
        if not success:
            assert selected["reason"] == "a verification condition has a countermodel"
    exact = []
    uri = f"llmlang://workspace/{work['workspace_id']}/object"
    for run_id in preview.get("run_ids", []):
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation.get("caller_impl_hash") == implementation:
            exact.append({"status": run["status"], "obligation": obligation, "certificate": run.get("certificate")})
    exact.sort(key=lambda item: item["obligation"]["obligation_hash"])
    if success:
        matched, = [item for item in exact if item["certificate"]]
        certificate = matched["certificate"]
        assert certificate == selected["checked_certificate"] and matched["obligation"]["kind"] == "body_conformance"
        assert certificate["format"] == FORMAT and b64decode(certificate["payload"], validate=True) == (
            key(semantics, wire).encode() + b"\x00\x00")
        assert all(item["certificate"] is None for item in exact if item["obligation"]["kind"] == "public_refinement")
    published = client.call("commit_workspace", request, succeeds=success)
    assert success or published["code"] == "VerificationFailed"
    return {"semantics": semantics, "body": stored["canonicalBody"], "ids": ids, "signature": signature,
            "rule": rule, "wire": wire, "run_roles": exact, "report_status": report["status"],
            "gate": "published" if success else published["code"],
            "sequence_roles": [{key: val for key, val in row.items() if key != "solver"} for row in rows]}, published


def cold_check(client, published, expected):
    """Follow the ordinary imported package proof without editing the certificate."""
    from mcp_e2e import published_verification_runs, scope

    imported = client.call("import_package", {"path": published["package_path"]})
    assert imported["snapshot_id"] == published["snapshot_id"]
    workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    checked = client.call("verify_workspace", scope(workspace))
    selected, = [row for row in proof_rows(checked, expected["ids"]["next"]) if row["kind"] == "body_conformance"]
    assert checked["report"]["ok"] and selected["status"] == "VERIFIED" and not selected["solver_check"]
    reuse = selected["verification_run_reuse"]
    assert reuse["source"] == "package" and reuse["certificate_rechecked"] and reuse["solver_check_avoided"]
    certified, = [item for item in expected["run_roles"] if item["certificate"]]
    certificate = certified["certificate"]
    run, obligation = next((row, ob) for row, ob in published_verification_runs(published["package_path"])
                           if row["runId"] == reuse["run_id"] and ob["obligationHash"] == reuse["obligation_hash"])
    assert run["certificate"] == selected["checked_certificate"] == certificate
    assert certified["obligation"]["obligation_hash"] == obligation["obligationHash"]
    return {"scope": obligation, "certificate": certificate, "rechecked": reuse["certificate_rechecked"],
            "source": reuse["source"], "solver_check": selected["solver_check"]}


def inventory(checkout):
    """Account for every production writer call and preserve the exact source pins."""
    server_sources = sorted((checkout / "draft/src/server").rglob("*.rs"))
    writes = [(path.relative_to(checkout).as_posix(), line.strip())
              for path in server_sources for line in path.read_text().splitlines()
              if "VerificationCertificate::for_local_run(" in line]
    current = [(path, line) for path, line in writes if '"example-proof/v1"' not in line]
    assert {path for path, _ in current} == {ALETHE, BOOL} and len(current) == 2, writes
    return current


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    source_files = (SEQ, BOOL, ALETHE, "draft/src/server/state_solver.rs", "draft/src/server/verification_runs.rs",
                    "draft/src/library/verification_certificate.rs", "draft/build/server/stdlib_io_packages.py",
                    f"{TESTS}/package_certificates_target.py", f"{TESTS}/mcp_e2e.py", ZIP)
    hashes = {}
    for name in source_files:
        pinned = subprocess.check_output(["git", "-C", args.checkout, "show", f'{P["baseline"]}:{name}'])
        assert pinned == (args.checkout / name).read_bytes()
        hashes[name] = sha256(pinned).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", P["server_source"],
                                       P["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    writers = inventory(args.checkout)
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve(strict=True)
    tools = {"server": digest(args.server), "z3": digest(args.z3), "rustc": digest(rustc)}
    assert tools == PINS
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import NEXT_BODY

    assert NEXT_BODY == BODIES["reference"]
    previous = runpy.run_path(str(args.checkout / ZIP))
    with TemporaryDirectory(prefix="rt07-first-event-cert-") as directory:
        scratch = Path(directory)
        origin, accepted, compiled, replay = {}, {}, {}, {}
        disabled = str(scratch / "absent")
        env = {"Z3": str(args.z3), "RUSTC": str(rustc), "LLMLANG_CERTIFICATE_CVC5": disabled,
               "LLMLANG_CERTIFICATE_CARCARA": disabled, "LC_ALL": "C"}
        try:
            with patch.dict(os.environ, env):
                proxy, logs = traced_z3(scratch)
                with patch.dict(os.environ, Z3=str(proxy)), server(args.server, scratch / "origin") as client:
                    for name in BODIES:
                        origin[name], package = author(client, name, previous["streams"], logs)
                        if name in POSITIVE:
                            accepted[name] = package
                            compiled[name] = native(client, package, rustc, scratch)
                with patch.dict(os.environ, Z3=str(proxy)), server(args.server, scratch / "cold") as client:
                    for name in POSITIVE:
                        replay[name] = cold_check(client, accepted[name], origin[name])
        finally:
            shutdown_suite_daemons()
    assert origin["reference"]["wire"] == origin["rename"]["wire"]
    assert replay["reference"]["certificate"] == replay["rename"]["certificate"]
    assert replay["reference"]["scope"]["obligationHash"] != replay["rename"]["scope"]["obligationHash"]
    print(json.dumps({"baseline": P["baseline"], "tools": tools, "source_hashes": hashes, "writers": writers,
                      "runner_sha256": digest(Path(__file__)), "protocol_sha256": digest(PROTOCOL_PATH),
                      "bodies_sha256": digest(BODY_PATH), "observer_template_sha256": digest(TEMPLATE),
                      "ordinary": origin, "cold": replay, "native": compiled,
                      "python": platform.python_version(), "kernel": [platform.release(), platform.machine()]},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
