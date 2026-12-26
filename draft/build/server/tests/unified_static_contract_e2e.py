"""Check ADR-062 construction and selective proof reuse over ordinary HTTP MCP."""

import argparse
import base64
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from state_mutation_target import binary, field
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session

OWNER = "statics"


def declaration(required):
    return [
        {"op": "put_state_contract", "id": "bound", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {
             "fields": [{"path": [key], "type": "I8"} for key in ("n", "other")]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                    "predicate": binary("eq", field("other" if required else "n"), {"op": "int", "value": required})}]},
        {"op": "put_structure", "id": "state", "name": OWNER + ".State", "parents": [],
         "copy_policy": "copyable", "fields": [{"name": key, "type": "I8"} for key in ("n", "other")], "contract_hash": local("bound")},
    ]


def slot(value, previous=None, structure=local("state")):
    operation = {"op": "put_static_variable", "name": "counter", "id": "slot", "structure": structure,
                 "canonical_initializer": f"State {{ n: {min(0, value)}, other: {value} }}"}
    if previous:
        operation.update(previous=previous, expected_hash=json.loads(previous)[2])
    return operation


def check(client, workspace, value, contract, key):
    response = verify(client, workspace)
    evidence = response["report"]["report"]
    proof, = evidence["state_construction_checks"]
    assert proof["static_revision"] == {"owner": OWNER, "name": "counter",
                                        "content_hash": json.loads(key)[2], "component_ordinal": 2}
    assert proof["state"] == {"n": 0, "other": value} and proof["contract_hash"] == contract
    assert proof["status"] == "VERIFIED" and "implementation_hash" not in proof
    assert any(row["contract_hash"] == contract and row["status"] == "VERIFIED"
               for row in evidence["state_compatibility_checks"])
    print(value, contract[:8], evidence["reused_state_checks"], response["cache_stats"], flush=True)
    return proof, evidence["reused_state_checks"], response["cache_stats"]


def refusals(client, draft):
    def refuse(key, ops, reason):
        failure = client.call("apply_change_set", {**scope(draft), "idempotency_key": key,
                              "operations": ops}, succeeds=False)
        assert reason in failure["message"], failure

    for mode in ("runtime", "disabled"):
        contract, record = declaration(0)
        contract["state_signature"]["compatibility"] = mode
        refuse(mode, [contract, record, slot(0)], "unsupported static construction contract")
    contract, record = declaration(0)
    contract["rules"][0]["check_boundary"] = "transaction_commit"
    refuse("transaction", [contract, record, slot(0)], "unsupported static invariant boundary")
    for index, expr in enumerate(("counter.n", "statics::counter.n")):
        refuse(f"read{index}", [*declaration(0), slot(0),
               {"op": "put_contract", "id": "c", "rules": []},
               {"op": "put_function", "id": "read", "signature": "() -> I8",
                "canonical_body": "{ return " + expr + "; }", "provided_contract": local("c")}],
               "unsupported scalar expression")


def exercise(binary, state, store, certificates):
    with session(binary, state, store) as client:
        draft = create(client, OWNER)
        refusals(client, draft)
        work = apply(client, draft, "initial", *declaration(0), slot(0),
                     {"op": "put_contract", "id": "plain", "rules": [{"kind": "ensures", "predicate": "result == 9"}]},
                     {"op": "put_function", "id": "body", "signature": "() -> I32",
                      "canonical_body": "{ return 9i32; }", "provided_contract": local("plain")},
                     {"op": "put_interface", "id": "api", "signature": "() -> I32", "name": OWNER + ".value",
                      "public_contract": local("plain")},
                     {"op": "bind", "interface": local("api"), "implementation": local("body"),
                      "expected_implementation": None})
        ids = work["identities"]
        first, reused, _ = check(client, work, 0, ids["bound"], ids["slot"])
        assert reused == 0
        repeat, reused, _ = check(client, work, 0, ids["bound"], ids["slot"])
        assert reused == (1 if certificates else 2)
        if certificates:
            assert first["certificate_evidence"]["source"] == "generated", first
            assert repeat["certificate_evidence"]["source"] == "replayed" and not repeat["solver_check"]
            folder = state / "proof-cache" / "certificates"
            path = folder / first["certificate_query_digest"]
            path.write_bytes(b"invalid")
            repaired, _, _ = check(client, work, 0, ids["bound"], ids["slot"])
            assert repaired["solver_check"] and repaired["certificate_evidence"]["source"] == "generated"
        initial = publish(client, work)
        if certificates:
            # Static revisions have no caller implementation. Never attach
            # their checked Alethe proof to the unrelated value() function.
            proof = first["checked_certificate"]
            assert proof == repeat["checked_certificate"] == repaired["checked_certificate"]
            size = len(base64.b64decode(proof["payload"], validate=True))
            assert 0 < size < 10_000
            tables = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]
            assert all(r.get("certificate") != proof for r in tables["verification_runs"].values())
            print("static local only", store, first["static_revision"], first["certificate_query_digest"], size)
        work = client.call("open_workspace", {"package_name": OWNER})
        bad = client.call("apply_change_set", {**scope(work), "idempotency_key": "invalid",
                          "operations": [slot(-1, ids["slot"], ids["state"])]}, succeeds=False)
        assert "violates invariant" in str(bad), bad
        work = apply(client, work, "change", slot(1, ids["slot"], ids["state"]))
        new = work["identities"]["slot"]
        second, reused, stats = check(client, work, 1, ids["bound"], new)
        assert reused == 1 and stats["verdicts"] == {"hits": 2, "misses": 0 if certificates else 1}
        assert stats["direct_z3_checks_started"] == 1
        if certificates:
            assert second["certificate_query_digest"] != first["certificate_query_digest"]
            assert second["solver_check"] and second["certificate_evidence"]["source"] == "generated"
            (folder / second["certificate_query_digest"]).write_bytes(path.read_bytes())
            repaired, _, _ = check(client, work, 1, ids["bound"], new)
            assert repaired["solver_check"] and repaired["certificate_evidence"]["source"] == "generated"
        changed = publish(client, work)
        assert initial["version_hash"] != changed["version_hash"]
        work = client.call("open_workspace", {"package_name": OWNER})
        bad = client.call("apply_change_set", {**scope(work), "idempotency_key": "changed_invalid",
                          "operations": [*declaration(2), slot(1, new)]}, succeeds=False)
        assert "violates invariant" in bad["message"], bad
        work = apply(client, work,
                     "change_rule", *declaration(1), slot(1, new))
        final = work["identities"]
        assert final["bound"] != ids["bound"]
        third, reused, stats = check(client, work, 1, final["bound"], final["slot"])
        if certificates:
            assert third["solver_check"] and third["certificate_query_digest"] != second["certificate_query_digest"]
        assert reused == 1 and stats["direct_z3_checks_started"] == 2
        assert publish(client, work)["version_hash"] != changed["version_hash"]
    with session(binary, state, store) as client:
        cold = client.call("open_workspace", {"package_name": OWNER})
        last, _, _ = check(client, cold, 1, final["bound"], final["slot"])
        if certificates:
            assert last["certificate_evidence"]["source"] == "replayed"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--certificates", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        for store in ("file", "sqlite"):
            exercise(args.binary.resolve(strict=True), Path(tmp) / store, store, args.certificates)
