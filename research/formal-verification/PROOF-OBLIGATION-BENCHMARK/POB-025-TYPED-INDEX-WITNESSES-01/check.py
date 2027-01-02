"""Collect ordinary typed index attempts and exact native byte witnesses."""

import argparse
from hashlib import file_digest, sha256
from itertools import product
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
PLAN = HERE / "protocol.json"
P = json.loads(PLAN.read_bytes())
BODIES_PATH = HERE / "bodies.json"
BODIES = {name: entry["canonicalBody"] for name, entry in json.loads(BODIES_PATH.read_bytes()).items()}
RT = "research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01"
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
TESTS = "draft/build/server/tests"
DIRECT = ("direct_reference", "direct_alternative", "direct_shifted")
ALPHABET = (0, 128, 255)
SERVER_PIN = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
Z3_PIN = "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"
RUSTC_PIN = "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"
RULES = [
    {"kind": "requires", "predicate": "slice::len(bytes) <= 3usize"},
    {"kind": "requires", "predicate": "0 <= i and i < (slice::len(bytes) as I64)"},
    {"kind": "ensures", "predicate": "result == 256 * i + (bytes[i] as I64)"},
]


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def author_direct(client, package, names, typed):
    from mcp_e2e import apply_request, local

    ws = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "lookup", "rules": RULES if typed else []}]
    for name in names:
        operations.extend([
            {"op": "put_function", "id": name, "signature": "(bytes: ByteSlice, i: I64) -> I64",
             "canonical_body": BODIES[name], "provided_contract": local("lookup")},
            {"op": "put_interface", "id": name + "_api", "name": package + "." + name,
             "public_contract": local("lookup")},
            {"op": "bind", "interface": local(name + "_api"), "implementation": local(name),
             "expected_implementation": None},
        ])
    request = apply_request(ws["workspace_id"], 0, "typed-lookup", operations)
    result = client.client.call_tool("apply_change_set", request)
    payload = result.get("structuredContent") or json.loads(result["content"][0]["text"])
    return {"authoring_error": payload} if result.get("isError", False) else payload


def inspect(client, applied, names):
    ids = applied["identities"]
    tables = client.call("inspect_spg", {"workspace_id": applied["workspace_id"]})["tables"]
    for name in names:
        row = tables["functions"][ids[name]]
        contract = tables["interfaces"][ids[name + "_api"]]["publicContractHash"]
        assert row["canonicalBody"] == BODIES[name] and row["providedContractHash"] == contract == ids["lookup"]
    return ids


def direct_proofs(client, stream, new_wires):
    from mcp_e2e import scope

    results = {}
    for candidate in DIRECT:
        offsets = {path: path.stat().st_size for path in stream.iterdir()}
        work = author_direct(client, "typed_" + candidate, (candidate,), True)
        if "authoring_error" in work:
            results[candidate] = {"body": BODIES[candidate], **work}
            continue
        ids = inspect(client, work, (candidate,))
        tables = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
        rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == ids["lookup"]]
        assert sorted((row["kind"], row["predicate"]["expression"]) for row in rules) == sorted(
            (row["kind"], row["predicate"]) for row in RULES
        ), rules
        preview = client.call("verify_workspace", scope(work))
        ok = preview["report"]["ok"]
        result = client.call("commit_workspace", scope(work), succeeds=ok)
        assert ok or result["code"] == "VerificationFailed"
        assert not ok or candidate != "direct_shifted"
        results[candidate] = {"body": BODIES[candidate], "report": preview["report"], "ids": ids,
                              "stored_rules": sorted(rules, key=lambda row: row["ruleHash"]),
                              "assertions": new_wires(stream, offsets),
                              "gate": "published" if ok else result["code"]}
    return results


def direct_inputs():
    """Use the original roster plus the separately tagged, arbitrary-byte extension."""
    for length in range(4):
        for requested in range(-1, 4):
            yield "corpus", tuple(range(length)), requested
    for length in range(4):
        for data in product(ALPHABET, repeat=length):
            for requested in range(-1, 4):
                yield "varied", data, requested


def expected_byte(data, requested, label):
    """Compute the exact expected and selected indices before looking up byte values."""
    if not 0 <= requested < len(data):
        return {"returned": -1, "admitted": False, "selected": None, "observed_byte": None, "expected_byte": None}
    selected = requested + (1 if label == "direct_shifted" else 0)
    observed = data[selected] if selected < len(data) else None
    return {"returned": -2 if observed is None else 256 * selected + observed, "admitted": True,
            "computed_index": selected, "selected": selected if observed is not None else None,
            "observed_byte": observed, "expected_byte": data[requested]}


def direct_native(client, rustc, scratch):
    """Call the actual typed exported functions with arbitrary slices through the stock Rust ABI."""
    from mcp_e2e import scope

    package = "pob025_native"
    work = author_direct(client, package, DIRECT, False)
    ids = inspect(client, work, DIRECT)
    preview = client.call("verify_workspace", scope(work))["report"]["report"]
    assert preview["status"] == "NO_OBLIGATIONS"
    published = client.call("commit_workspace", scope(work))
    roster = list(direct_inputs())
    incoming = "".join(" ".join(map(str, (requested, *data))) + "\n" for _, data, requested in roster)
    expected = {name: [{"group": group, "input": [data, i], **expected_byte(data, i, name)} for group, data, i in roster]
                for name in DIRECT}
    modes = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        build = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": optimize})
        assert build["verification_status"] == "unchecked"
        artifact = Path(build["artifact"])
        harness = (HERE / "native-observer.rs.in").read_text()
        for name in DIRECT:
            suffix = name.removeprefix("direct_").upper()
            harness = harness.replace("{{" + suffix + "}}", build["exports"][package + "." + name])
        source, executable = scratch / "observer.rs", scratch / "observer"
        source.write_text(harness)
        try:
            subprocess.run([rustc, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                            source, "-o", executable], check=True, capture_output=True, timeout=25)
            result = subprocess.run([executable], input=incoming, text=True, check=True, capture_output=True, timeout=20)
            assert not result.stderr
            rows = [[int(item) for item in line.split()] for line in result.stdout.splitlines()]
            assert len(rows) == len(roster)
            for index, values in enumerate(rows):
                assert len(values) == len(DIRECT)
                for column, label in enumerate(DIRECT):
                    assert values[column] == expected[label][index]["returned"], (label, roster[index], values)
            modes[mode] = {"library_sha256": digest(artifact), "library_bytes": artifact.stat().st_size,
                           "observer_sha256": digest(executable), "harness_sha256": digest(source),
                           "status": build["verification_status"], "actual": rows}
        finally:
            artifact.unlink(missing_ok=True)
            executable.unlink(missing_ok=True)
    return {"subjects": ids, "expected": expected, "modes": modes, "native_check_status": "NO_OBLIGATIONS"}


def scan(client, stream, label, new_wires):
    """Capture exact bytes of the mixed array and length goals bound to the stored read."""
    from mcp_e2e import apply_request, read_object, scope
    from stdlib_io_packages import first_byte_declarations

    package = "pob025_" + label
    work = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    applied = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "scan", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *first_byte_declarations(package, BODIES[label]),
    ]))
    identity = applied["identities"]
    implementation = identity["first_byte"]
    contract = identity["first_byte_contract"]
    snapshot = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    stored = snapshot["functions"][implementation]
    assert stored["canonicalBody"] == BODIES[label] and stored["providedContractHash"] == contract
    assert snapshot["interfaces"][identity["first_byte_api"]]["publicContractHash"] == contract
    offsets = {path: path.stat().st_size for path in stream.iterdir()}
    request = scope(applied)
    preview = client.call("verify_workspace", request)
    report = preview["report"]["report"]
    wire, = [wire for wire in new_wires(stream, offsets) if "(declare-const bytes " in wire]
    relevant = report["sequence_checks"]
    assert {row["kind"] for row in relevant} == {"body_conformance", "public_refinement"}
    reference = label == "scan_reference"
    wanted = "VERIFIED" if reference else "UNKNOWN"
    assert all(row["status"] == wanted and row["implementation_hash"] == implementation and
               "checked_certificate" not in row for row in relevant), relevant
    assert preview["report"]["ok"] == reference
    published = client.call("commit_workspace", request, succeeds=reference)
    assert reference or published["code"] == "VerificationFailed"
    uri = f"llmlang://workspace/{work['workspace_id']}/object"
    attempts = []
    for run_id in preview.get("run_ids", []):
        row = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{row['obligation_hash']}")["row"]
        attempts.append({"status": row["status"], "obligation": obligation})
    return {"source": stored["canonicalBody"], "implementation": implementation, "contract": contract,
            "status": report["status"], "gate": "published" if reference else published["code"],
            "checks": [{key: val for key, val in row.items() if key != "solver"} for row in relevant],
            "runs": sorted(attempts, key=lambda row: row["obligation"]["obligation_hash"]), "assertions": wire}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    paths = (f"{RT}/check.py", f"{RT}/audit.py", f"{BENCH}/cases/POB-025.json",
             "draft/src/server/sequence_proof.rs", "draft/src/server/native.rs",
             f"{TESTS}/package_certificates_target.py", f"{TESTS}/mcp_e2e.py", "draft/build/server/stdlib_io_packages.py")
    source_hashes = {}
    for path in paths:
        data = subprocess.check_output(["git", "-C", args.checkout, "show", f'{P["baseline"]}:{path}'])
        assert data == (args.checkout / path).read_bytes()
        source_hashes[path] = sha256(data).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", P["source_server"],
                                       P["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve(strict=True)
    tools = {"server": digest(args.server), "rustc": digest(rustc), "z3": digest(args.z3)}
    assert tools == {"server": SERVER_PIN, "rustc": RUSTC_PIN, "z3": Z3_PIN}
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import FIRST_BYTE

    assert BODIES["scan_reference"] == FIRST_BYTE
    prior = runpy.run_path(str(args.checkout / RT / "check.py"))
    with TemporaryDirectory(prefix="pob025-typed-witness-") as directory:
        scratch = Path(directory)
        try:
            with patch.dict(os.environ, Z3=str(args.z3), RUSTC=str(rustc)):
                proxy, stream = traced_z3(scratch)
                with patch.dict(os.environ, Z3=str(proxy)), server(args.server, scratch / "catalog") as client:
                    proved = direct_proofs(client, stream, prior["new_wires"])
                    observed = {label: scan(client, stream, label, prior["new_wires"])
                                for label in ("scan_reference", "scan_shifted")}
                    native = direct_native(client, rustc, scratch)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": P["baseline"], "tools": tools, "source_hashes": source_hashes,
                      "runner_sha256": digest(Path(__file__)), "protocol_sha256": digest(PLAN),
                      "bodies_sha256": digest(BODIES_PATH), "native_template_sha256": digest(HERE / "native-observer.rs.in"),
                      "direct_rules": RULES, "direct_proofs": proved, "scan": observed, "direct_native": native,
                      "python": platform.python_version(), "host": [platform.release(), platform.machine()]},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
