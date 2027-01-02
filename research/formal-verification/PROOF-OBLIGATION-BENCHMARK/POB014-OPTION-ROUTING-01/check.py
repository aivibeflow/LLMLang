"""Replay option presence, independent result observations and ordinary proof routing."""

import argparse
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASELINE = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_HASH = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SUITE = "draft/build/server/tests"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SOURCE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-014.json"
SIGNATURE = "(tag: I64, n: I64) -> I64"


def digest(path):
    """Read a file and identify its exact observed bytes."""
    return sha256(path.read_bytes()).hexdigest()


def author(client, package_name, names, bodies, strong):
    """Use the normal authoring profile with explicitly named proof contracts."""
    from mcp_e2e import apply_request, local

    ws = client.call("create_package", {"name": package_name, "language_version": "2.5.8.1.1"})
    rules = [
        {"kind": "requires", "predicate": "0 <= tag <= 1"},
        {"kind": "requires", "predicate": "-1 <= n <= 1"},
        {"kind": "ensures", "predicate": "((tag == 0 and result == -2) or (tag == 1 and result == n))"},
    ] if strong else []
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "option_contract", "rules": rules},
    ]
    for name in names:
        signature = SIGNATURE if name == "tagged" else "safe " + SIGNATURE
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": bodies[name], "provided_contract": local("option_contract")},
            {"op": "put_interface", "id": name + "_api", "name": name,
             "public_contract": local("option_contract")},
            {"op": "bind", "interface": local(name + "_api"), "implementation": local(name),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(name + "_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob014_" + name}},
        ])
    return client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "author-option", operations))


def resolve(client, address, ws, names, bodies):
    """Read stored function, signature, selectors and exact subjects."""
    data = client.call("inspect_spg", address)
    tables = data["tables"]
    ids = ws["identities"]
    claim = ids["option_contract"]
    selections = {}
    for name in names:
        key = ids[name]
        function = tables["functions"][key]
        api = tables["interfaces"][ids[name + "_api"]]
        signature = tables["function_signatures"][function["functionSignatureHash"]]
        row, = [row for row in tables["bindings"].values()
                if row["interfaceHash"] == ids[name + "_api"]]
        assert row["implHash"] == key and api["publicContractHash"] == claim
        assert function["canonicalBody"] == bodies[name] and function["providedContractHash"] == claim
        selections[name] = {"implementation": key, "source": function["canonicalBody"],
                            "signature": signature["functionSignatureContent"], "binding": row}
    return selections


def report(client, ws):
    """Retain route status, actual obligations and selected verifier identities."""
    from mcp_e2e import read_object, scope

    response = client.call("verify_workspace", scope(ws))
    result = response["report"]["report"]
    records = []
    root = f"llmlang://workspace/{ws['workspace_id']}/object"
    for run_id in response.get("run_ids", []):
        attempt = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation_id = attempt["obligation_hash"]
        obligation = read_object(client, f"{root}/verification_obligations/{obligation_id}")["row"]
        records.append({"status": attempt["status"], "obligation": obligation})
    return {"ok": response["report"]["ok"], "status": result["status"],
            "wire_sha256": result.get("boogie_source_sha256"),
            "checks": result.get("checks", []), "unsupported": result.get("unsupported", []),
            "run_ids_field_returned": "run_ids" in response, "attempts": sorted(records, key=lambda row: row["obligation"]["obligation_hash"])}


def replay(client, bodies):
    """Compare strong-claim routing to independent native outcomes under plain contracts."""
    from mcp_e2e import scope

    decisions = {}
    names = ("typed", "tagged", "truthiness")
    for name in names:
        ws = author(client, "pob014_claim_" + name, (name,), bodies, True)
        digest_rows = resolve(client, {"workspace_id": ws["workspace_id"]}, ws, (name,), bodies)
        route = report(client, ws)
        accepted = route["ok"]
        published = client.call("commit_workspace", scope(ws), succeeds=accepted)
        if accepted:
            assert route["status"] == "VERIFIED" and name != "truthiness"
            decision = "verified_and_published"
        else:
            assert published["code"] == "VerificationFailed"
            decision = published["code"]
        decisions[name] = {"subjects": digest_rows, "report": route, "ordinary_publication": decision}

    plain = author(client, "pob014_native_observation", names, bodies, False)
    route = report(client, plain)
    assert route["ok"]
    snapshot = client.call("commit_workspace", scope(plain))
    selected = resolve(client, {"snapshot_id": snapshot["snapshot_id"]}, plain, names, bodies)
    assert all(decisions[name]["subjects"][name]["source"] == selected[name]["source"] for name in names)

    expected = {label: n if tag == 1 else -2 for label, tag, n in PROTOCOL["cases"]}
    runs = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        response = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                               "artifact_kind": "c_shared", "optimize": optimize})
        path = Path(response["artifact"])
        handle = ctypes.CDLL(str(path))
        rows = {}
        for name in names:
            function = getattr(handle, "llmlang_c_pob014_" + name)
            function.argtypes = (ctypes.c_int64, ctypes.c_int64)
            function.restype = ctypes.c_int64
            actual = {label: function(tag, n) for label, tag, n in PROTOCOL["cases"]}
            discrepancies = [label for label, value in actual.items() if expected[label] != value]
            assert discrepancies == (["present-zero"] if name == "truthiness" else [])
            rows[name] = {"observed_encoded_outcomes": actual, "discrepancies": discrepancies}
        runs[mode] = {"artifact_digest": digest(path), "artifact_status": response["verification_status"],
                      "artifact_bytes": path.stat().st_size, "observations": rows}
        path.unlink()
    return {"strong_routes": decisions, "ordinary_native_fixture": {"report": route, "selections": selected,
            "expected": expected, "runs": runs}}


def main():
    """Pin exact inputs and ordinary executable before collecting either type of evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("server", type=Path)
    parser.add_argument("capture", type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    sources = {}
    for path in (SOURCE, CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        material = subprocess.check_output(["git", "-C", root, "show", BASELINE + ":" + path])
        assert material == (root / path).read_bytes()
        sources[path] = sha256(material).hexdigest()
    assert digest(args.server) == SERVER_HASH
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE,
                                       "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons
    body_path = HERE / "bodies.json"
    bodies = {k: v["canonicalBody"] for k, v in json.loads(body_path.read_text()).items()}
    try:
        with TemporaryDirectory(prefix="llmlang-option-route-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    observations = replay(client, bodies)
            tagged = observations["strong_routes"]["tagged"]["report"]
            proof_input = Path(directory) / (tagged["wire_sha256"] + ".bpl")
            assert digest(proof_input) == tagged["wire_sha256"]
            assert not any(observations["strong_routes"][name]["report"]["wire_sha256"]
                           for name in ("typed", "truthiness"))
            args.capture.write_bytes(proof_input.read_bytes())
    finally:
        shutdown_suite_daemons()
    hashes = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    print(json.dumps({"baseline": BASELINE, "source_hashes": sources, "python": platform.python_version(),
                      "checker": digest(Path(__file__)), "bodies": digest(body_path), "server": SERVER_HASH,
                      "verifiers": hashes, **observations}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
