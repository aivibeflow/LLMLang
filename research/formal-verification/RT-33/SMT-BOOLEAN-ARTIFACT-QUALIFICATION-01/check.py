"""Qualify exact published Boolean payloads and the compiled finite kernel slice."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
FORMAT = "llmlang-bool-enumeration/v1"
RT07 = Path("research/formal-verification/RT-07")
KERNEL = Path("draft/src/server/boolean_certificates.rs")
RECEIPTS = Path("draft/src/server/proof_receipts.rs")


def sha(value):
    return hashlib.sha256(value).hexdigest()


def digest(path):
    return sha(path.read_bytes())


def key(manifest, wire):
    data = [FORMAT, manifest["language_version"], manifest["language_component_registry_digest"], wire]
    return sha(json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode())


def cargo_fragment(root):
    kernel = (root / KERNEL).read_bytes()
    receipt = (root / RECEIPTS).read_bytes()
    constants = [line for line in kernel.splitlines()
                 if any(marker in line for marker in (b"const FORMAT:", b"const MAX_VARIABLES:", b"const MAX_INPUT:"))]
    harness = (HERE / "harness.rs").read_bytes()
    assert len(constants) == 3
    assert all(line.removeprefix(b"pub(super) ") in harness for line in constants)
    return {
        "harness.rs": harness,
        "ordinary_kernel.rs": kernel[kernel.index(b"enum Term {"):kernel.index(b"pub(super) fn replay(")],
        "query_digest.rs": (b"use serde_json::Value;\nuse sha2::{Digest, Sha256};\n"
                            + receipt[receipt.index(b"pub(super) fn digest("):receipt.index(b"pub(super) fn receipt_key(")])
    }


def linked_libraries(executable):
    report = subprocess.check_output(["ldd", executable], text=True)
    paths = re.findall(r"(?m)^\s*(?:\S+ => )?(/\S+) \(0x[0-9a-f]+\)$", report)
    assert paths
    return {str(Path(path).resolve()): digest(Path(path)) for path in paths}


def compile_and_check(args, work, fixtures):
    generated = cargo_fragment(args.root)
    for name, text in generated.items():
        (work / name).write_bytes(text)
    rlibs = {"serde_json": args.serde_json, "sha2": args.sha2}
    libraries = [word for directory in sorted({p.parent for p in rlibs.values()})
                 for word in ("-L", f"dependency={directory}")]
    externs = [word for name, path in rlibs.items() for word in ("--extern", f"{name}={path}")]
    verifier = work / "finite-checker"
    phases = {}
    for level in ("0", "3"):
        options = ["--edition=2021", "-C", f"opt-level={level}", "-C", "debuginfo=0",
                   "-C", "strip=symbols", "--remap-path-prefix", f"{work}=/llmlang-boolean-qualification"]
        subprocess.run([args.rustc, *options, *libraries, *externs, work / "harness.rs", "-o", verifier],
                       check=True, timeout=35)
        response = subprocess.run([verifier], input=json.dumps(fixtures), text=True, check=True,
                                  capture_output=True, timeout=15)
        assert not response.stderr
        binary = verifier.read_bytes()
        assert binary[:7] == b"\x7fELF\x02\x01\x01" and int.from_bytes(binary[18:20], "little") == 62
        phases["O" + level] = {"sha256": sha(binary), "bytes": len(binary),
                               "linked_libraries": linked_libraries(verifier), "observations": json.loads(response.stdout),
                               "options": [option.replace(str(work), "$WORK") for option in options]}
        verifier.unlink()
    return {"compiled_sections": {name: sha(text) for name, text in generated.items()},
            "rlibs": {name: digest(path) for name, path in rlibs.items()}, "builds": phases}


def archive(root):
    from mcp_e2e import published_verification_runs

    zip_ = json.loads((root / RT07 / "ZIP-BOOLEAN-CERTIFICATE-01/evidence.json").read_text())
    first = json.loads((root / RT07 / "FIRST-EVENT-CERTIFICATE-01/evidence-37.json").read_text())
    manifests = {
        "zip": zip_["manifests"]["reference"],
        "first": dict(zip(("language_version", "language_component_registry_digest"),
                          first["ordinary"]["reference"]["semantics"], strict=True)),
    }
    source = {"zip": zip_["ordinary"]["reference"]["wire"], "first": first["ordinary"]["reference"]["wire"]}
    faults = [
        ("zip_wrong_order", zip_["manifests"]["right_first"], zip_["ordinary"]["right_first"]["wire"], 4),
        ("zip_missing_pair", zip_["manifests"]["missing_pair"], zip_["ordinary"]["missing_pair"]["wire"], 4),
        ("first_drop", manifests["first"], first["ordinary"]["drop"]["wire"], 2),
        ("first_continue", manifests["first"], first["ordinary"]["continue"]["wire"], 2),
    ]
    expected = {key(manifests[name], wire): name for name, wire in source.items()}
    loaded = {}
    for run, obligation in published_verification_runs(root / "draft/packages/stdlib"):
        certificate = run.get("certificate")
        if not certificate or certificate["format"] != FORMAT:
            continue
        payload = base64.b64decode(certificate["payload"], validate=True)
        name = expected[payload[:64].decode()]
        assert run["status"] == "VERIFIED" and obligation["kind"] == "body_conformance"
        loaded[name] = {"wire": source[name], "manifest": manifests[name], "payload": list(payload),
                        "run_id": run["runId"], "obligation_hash": run["obligationHash"],
                        "verification_context_hash": obligation["verificationContextHash"],
                        "implementation": obligation["callerImplHash"]}
    assert set(loaded) == {"first", "zip"}
    return loaded, faults


def cold_import(args, scratch, rows):
    from mcp_e2e import scope, server, stop_suite_daemon
    from package_certificates_target import history_counts, import_stdlib, queries_sent, traced_z3

    state = scratch / "cold"
    with patch.dict(os.environ, Z3=str(args.z3)):
        wrapper, logs = traced_z3(scratch)
    try:
        with patch.dict(os.environ, Z3=str(wrapper)), server(args.server, state, state_store="json") as client:
            workspace = import_stdlib(client)
            assert not (state / "proof-cache").exists() and not (state / "run-provenance").exists()
            result = client.call("verify_workspace", scope(workspace))
            assert result["report"]["ok"], (result["report"]["report"]["status"], result["report"]["report"].get("reason"), [failure["kind"] for failure in result["failures"]])
            checks = result["report"]["report"]["sequence_checks"]
            rechecked = [row for row in checks if "verification_run_reuse" in row]
            expected = {proof["run_id"]: proof for proof in rows.values()}
            assert len(rechecked) == len(expected) == 2
            observed = {}
            for check in rechecked:
                reuse = check["verification_run_reuse"]
                exact = expected[reuse["run_id"]]
                assert reuse == {"source": "package", "run_id": exact["run_id"], "obligation_hash": exact["obligation_hash"],
                                 "certificate_rechecked": True, "solver_check_avoided": True}
                assert check["status"] == "VERIFIED" and not check["solver_check"]
                assert check["implementation_hash"] == exact["implementation"] and check["kind"] == "body_conformance"
                assert list(base64.b64decode(check["checked_certificate"]["payload"], validate=True)) == exact["payload"]
                assert check["certificate_evidence"]["query_digest"] == bytes(exact["payload"][:64]).decode()
                observed[reuse["run_id"]] = check
            current = json.loads((state / "state.json").read_text())["workspaces"][workspace["workspace_id"]]
            sent = queries_sent(logs, current["program"]["manifest"])
            assert sent and all(bytes(exact["payload"][:64]).decode() not in sent for exact in expected.values())
            counts = history_counts(result)
            assert counts == {"package_rows": 2, "local_rows": 0, "certificates_rechecked": 2, "solver_checks_avoided": 2}
            return {"checks": observed, "history": counts, "other_actual_queries": sorted(sent),
                    "direct_solver_requests": result["cache_stats"]["direct_z3_checks_started"]}
    finally:
        stop_suite_daemon(state)


def make_fixtures(rows, faults):
    fixtures = []
    manifest = rows["first"]["manifest"]

    def add(name, wire, accepted=False, supported=True, indices=(0,), exact_manifest=manifest, payload=None):
        actual_key = key(exact_manifest, wire)
        fixtures.append({"id": name, "wire": wire, "manifest": exact_manifest,
                         "payload": list(actual_key.encode()) + list(indices) if payload is None else list(payload),
                         "expected": {"key": actual_key, "supported": supported, "accepted": accepted}})

    for name, row in rows.items():
        wire, exact, payload = row["wire"], row["manifest"], bytes(row["payload"])
        add(name, wire, accepted=True, exact_manifest=exact, payload=payload)
        add(name + "_wrong_key", wire, exact_manifest=exact, payload=b"x" + payload[1:])
        add(name + "_truncated", wire, exact_manifest=exact, payload=payload[:-1])
        add(name + "_extended", wire, exact_manifest=exact, payload=payload + b"\0")
        add(name + "_out_of_range", wire, exact_manifest=exact, payload=payload[:-1] + b"\xff")
    for name, exact, wire, valuations in faults:
        add(name, wire, exact_manifest=exact, indices=[0] * valuations)
    variables = "".join(f"(declare-const v{i} Bool)" for i in range(8))
    add("variables_at_limit", variables + "(assert false)", accepted=True, indices=[0] * 256)
    add("variables_over_limit", variables + "(declare-const v8 Bool)(assert false)", supported=False)
    assertions = "(assert true)" * 255 + "(assert false)"
    add("assertions_at_limit", assertions, accepted=True, indices=[255])
    add("assertions_over_limit", assertions + "(assert true)", supported=False)
    add("index_true_in_range", assertions, indices=[254])
    padded = "(assert false)".ljust(8192)
    add("bytes_at_limit", padded, accepted=True)
    add("bytes_over_limit", padded + " ", supported=False)
    deep = "(not " * 64 + "false" + ")" * 64
    add("depth_at_limit", f"(assert {deep})", accepted=True)
    add("depth_over_limit", f"(assert (not {deep}))", supported=False)
    add("unsupported_int_sort", "(declare-const x Int)(assert (= x x))", supported=False)
    add("unsupported_bv_sort", "(declare-const x (_ BitVec 8))(assert (= x x))", supported=False)
    add("unsupported_assumption_command", "(declare-const x Bool)(assert x)(check-sat-assuming ((not x)))",
        supported=False)
    add("unsupported_unicode_name", "(declare-const é Bool)(assert (not é))", supported=False)
    return fixtures


def check_inputs(root):
    """Qualify the historical roadmap at its baseline and the executable inputs in place."""
    roadmap = "research/formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md"
    for relative, fingerprint in PROTOCOL["pinned_files"].items():
        if relative == roadmap:
            revision = PROTOCOL["baseline"]
            payload = subprocess.check_output(["git", "-C", root, "show", f"{revision}:{relative}"])
        else:
            payload = (root / relative).read_bytes()
        if sha(payload) != fingerprint:
            raise ValueError(f"input differs from the qualification protocol: {relative}")


def main():
    parser = argparse.ArgumentParser()
    for field in ("root", "server", "z3", "rustc", "serde_json", "sha2", "output"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    for key_, value in vars(args).items():
        setattr(args, key_, value.resolve())
    check_inputs(args.root)
    assert digest(args.server) == PROTOCOL["server_sha256"]
    for directory in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / directory))
    rows, faults = archive(args.root)
    fixtures = make_fixtures(rows, faults)
    with tempfile.TemporaryDirectory(prefix="boolean-qualification-") as temporary:
        scratch = Path(temporary)
        cold = cold_import(args, scratch, rows)
        compiled = compile_and_check(args, scratch, fixtures)
    for build in compiled["builds"].values():
        assert build["observations"] == [row["expected"] for row in fixtures]
    payload = {"protocol_sha256": digest(HERE / "protocol.json"), "rows": rows, "cold": cold,
               "fixtures": fixtures, "artifact_slices": compiled,
               "runtime": {"python": platform.python_version(), "server_sha256": digest(args.server),
                           "z3_sha256": digest(args.z3), "rustc_sha256": digest(args.rustc),
                           "rustc_version": subprocess.check_output([args.rustc, "-vV"], text=True)}}
    args.output.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
