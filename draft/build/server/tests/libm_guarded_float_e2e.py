"""Re-author the five ordinary libm functions and their actual local closure."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, apply_request, local, scope, server, stop_suite_daemon


def rows(table):
    return json.loads((DRAFT / "packages" / "libm" / f"{table}.json").read_bytes())


def operations(additional=()):
    functions = {row["implHash"]: row for row in rows("functions")}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in rows("function_signatures")}
    interfaces = {row["interfaceHash"]: row for row in rows("interfaces")}
    roots = {"libm.sqrt_f16", "libm.from_f32_f16", "libm.to_f32_f16",
             "libm.round_ties_even_f32", "libm.round_ties_even_f64"}
    bindings = rows("bindings")
    selected = {row["implHash"] for row in bindings
                if interfaces[row["interfaceHash"]]["name"] in roots
                and bool(row["arch"]) == ("round_ties" not in interfaces[row["interfaceHash"]]["name"])}
    assert len(selected) == 5
    edges = rows("verification_obligations")
    closure = set(selected).union(additional)
    while True:
        added = {row["calleeImplHash"] for row in edges
                 if row["kind"] == "call_compatibility" and row["callerImplHash"] in closure} - closure
        if not added:
            break
        closure.update(added)
    if not additional:
        assert len(closure) == 18
    chosen = [row for row in bindings if row["implHash"] in closure]
    exports = {row["interfaceHash"] for row in chosen}
    contracts = {functions[key]["providedContractHash"] for key in closure}
    contracts.update(interfaces[key]["publicContractHash"] for key in exports)
    ops = [{"op": "set_version", "version": "1", "expected_version": None}]
    rules = rows("contract_rules")
    for key in sorted(contracts):
        ops.append({"op": "put_contract", "id": "c" + key[:16],
                    "rules": [{"kind": rule["kind"], "predicate": rule["predicate"]["expression"]}
                              for rule in rules if rule["contractHash"] == key]})
    for key in sorted(closure):
        row = functions[key]
        ops.append({"op": "put_function", "id": "f" + key[:16],
                    "signature": signatures[row["functionSignatureHash"]],
                    "canonical_body": row["canonicalBody"],
                    "provided_contract": local("c" + row["providedContractHash"][:16]),
                    "arch": row["arch"], "os": row["os"]})
    for key in sorted(exports):
        row = interfaces[key]
        ops.append({"op": "put_interface", "id": "i" + key[:16], "name": row["name"],
                    "public_contract": local("c" + row["publicContractHash"][:16])})
    for row in chosen:
        ops.append({"op": "bind", "interface": local("i" + row["interfaceHash"][:16]),
                    "implementation": local("f" + row["implHash"][:16]),
                    "arch": row["arch"], "os": row["os"], "expected_implementation": None})
    return ops, selected, closure


def plan(active, mutate=False, additional=()):
    ops, roots, closure = operations(additional)
    ids = {"f" + key[:16]: key for key in closure}
    assert len(ids) == len(closure)
    hardware = set()
    for op in list(ops):
        key = ids.get(op.get("id"))
        if key not in roots:
            continue
        if op["arch"]:
            assert (op["arch"], op["os"]) == ("x86_64", "linux")
            hardware.add(key)
        if not active:
            continue
        # Keep every provider and public contract. Strengthen the provided
        # guarantees to require actual proof jobs on all five new identities.
        signature = op["signature"]
        if not op["arch"]:
            rule = "(value != 2.5 or result == 2.0) and (value != 3.5 or result == 4.0)"
            if mutate:
                op["canonical_body"] = op["canonical_body"].replace("& 1) != 0", "& 1) == 0")
        elif signature.endswith("-> F32"):
            rule = "not is_finite(value) or exact(value, result)"
            if mutate:
                op["canonical_body"] = op["canonical_body"].replace('cpu_supports("f16c")',
                                                                      '!cpu_supports("f16c")')
        elif "F32" in signature:
            rule = "rounds_to(value, result)"
        else:
            rule = "bits(result) == bits(sqrt(value))"
        contract = "proof_" + op["id"]
        ops.insert(1, {"op": "put_contract", "id": contract,
                       "rules": [{"kind": "ensures", "predicate": rule}]})
        op["provided_contract"] = local(contract)
    return ops, ids, roots, closure, hardware


def author(client, active, mutate=False):
    ops, ids, roots, closure, hardware = plan(active, mutate)
    workspace = client.call("create_package", {"name": "libm", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "libm", ops))
    current = {key: edited["identities"][name] for name, key in ids.items()}
    assert {key for key in closure if current[key] != key} == (roots if active else set())
    preview = client.call("verify_workspace", scope(edited))["report"]
    report = preview["report"]
    checks = report["floating_checks"]
    jobs = {row["implementation_hash"]: row for row in checks if row["kind"] == "body_conformance"}
    if mutate:
        assert not preview["ok"]
        failures = [row for row in jobs.values() if row["status"] != "VERIFIED"]
        assert len(failures) == 3 and all(r["status"] == "REJECTED" for r in failures), failures
        assert {r["counterexample"]["value"]["type"]: r["failed"] for r in failures} == {
            "F16": "word-definedness", "F32": "body-postcondition", "F64": "body-postcondition",
        }, failures
        print("Rejected inverted feature guard and two reversed parity tests")
        client.call("commit_workspace", scope(edited), succeeds=False)
        return
    assert preview["ok"] and report["status"] == "PARTIALLY_VERIFIED", report
    assert checks and all(row["status"] == "VERIFIED" for row in checks)
    for key in roots:
        pin = current[key]
        boundaries = [row for row in report["primitive_boundaries"] if row["implementation_hash"] == pin]
        assert all(row["status"] == "ASSUMED" for row in boundaries)
        if active:
            assert set(jobs[pin].get("primitive_assumptions", [])) == {
                row["primitive_contract_hash"] for row in boundaries}
            assert len(boundaries) == (2 if key in hardware else 0)
        else:
            assert pin not in jobs
            assert (pin in report["no_behavioral_obligations"]) == (key not in hardware)
    committed = client.call("commit_workspace", scope(edited))
    print("Active" if active else "Original", len(checks), "verified checks", committed["snapshot_id"])
    return committed["snapshot_id"], set(current.values())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    for active, mutate in [(False, False), (True, False), (True, True)]:
        with TemporaryDirectory() as directory:
            state = Path(directory)
            try:
                with server(args.server.resolve(), state, state_store="json", timeout=600) as client:
                    result = author(client, active, mutate)
                if mutate:
                    continue
                snapshot, closure = result
                stop_suite_daemon(state)
                with server(args.server.resolve(), state, state_store="json", timeout=600) as client:
                    client.call("open_workspace", {"snapshot_id": snapshot})
                    tables = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "functions"})["tables"]
                    assert set(tables["functions"]) == closure
                    build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64"})
                    assert build["exports"]
                    print("Recovered and built", len(closure), "functions")
            finally:
                stop_suite_daemon(state)


if __name__ == "__main__":
    main()
