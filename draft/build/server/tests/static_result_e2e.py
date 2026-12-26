"""Closed unsigned construction through exact ADR-062 calls, proof history and startup."""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from static_certificate_scope import check_construction, git_recovery, tables
from static_initializer import constructor, initialize, layouts, slot
from unified_cycle_e2e import apply, entry, publish, verify
from unified_duplicates_e2e import create, session
from unified_static_contract_e2e import OWNER, declaration

FIRST = "n: (6u8 * 8u8) - 6u8, other: (17u8 + 3u8) / 4u8"
SECOND = "n: (84u16 / 2u16) as U8, other: 255u8 - 249u8"


def claim(other):
    return {"op": "put_contract", "id": "claim", "rules": [
        {"kind": "ensures", "predicate": f"record_result(n = 42, other = {other})"}]}


def prepare(client):
    ops = declaration(0)
    for field in ops[0]["state_signature"]["roles"][0]["shape"]["fields"] + ops[1]["fields"]:
        field["type"] = "U8"
    ops[0]["rules"][0]["predicate"]["right"]["value"] = 42
    w = apply(client, create(client, OWNER), "types", *ops, *layouts(), claim(5))
    ids = w["identities"]
    main = entry(OWNER, "main", "() -> ExitStatus", "{ return 9i32; }", ids["empty"])
    for i in (0, 2):
        main[i].update(arch="x86_64", os="linux")
    return apply(client, w, "entry", *main), ids


def inspect(client, w, expected, generated, starts, package=None):
    reply = verify(client, w)
    report = reply["report"]["report"]
    stats = reply["cache_stats"]
    assert stats["direct_z3_checks_started"] == starts, stats
    assert stats["certificates"] == {"generated": len(generated), "replayed": len(expected) - len(generated)}
    assert stats["boogie_batches_started"] == 0
    assert len(report["state_construction_checks"]) == len(report["record_result_checks"]) == len(expected)
    evidence = []
    for ids, value in expected:
        subject = ids["init"]
        body, = [r for r in report["record_result_checks"] if r["implementation_hash"] == subject]
        assert body["contract_hash"] == ids["claim"] and body["status"] == "VERIFIED"
        assert body["kind"] == "body_conformance" and body["struct_impl_hash"] == ids["state"]
        row, = [r for r in report["state_construction_checks"] if r["implementation_hash"] == subject]
        assert row["contract_hash"] == ids["bound"] and row["status"] == "VERIFIED"
        assert row["solver_check"] == (subject in generated)
        if subject in generated:
            assert "verification_run_reuse" not in row
        if package:
            run = package["verification_runs"][row["verification_run_reuse"]["run_id"]]
            assert run["certificate"] == row["checked_certificate"]
            obligation = package["verification_obligations"][run["obligationHash"]]
            assert obligation["callerImplHash"] == subject
            assert row["verification_run_reuse"]["source"] == "package"
            assert row["verification_run_reuse"]["certificate_rechecked"]
        proof, _, _ = check_construction(ids, w["manifest"], row, subject in generated, 42, value)
        evidence.append(dict(proof, claim=ids["claim"], slot=ids["counter"]))
    return evidence


def refusals(binary, root, store):
    with session(binary, root / "refusals", store) as client:
        w, ids = prepare(client)

        def refuse(key, operation):
            error = client.call("apply_change_set", {**scope(w), "idempotency_key": key,
                                "operations": [operation]}, succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error

        # The mathematical result alone is insufficient. Fail at the offending intermediate.
        for i, expr in enumerate(("255u8 + 1u8 - 214u8", "0u8 - 1u8 + 43u8", "16u8 * 16u8 - 214u8",
                                  "42u8 / (1u8 - 1u8)", "298u16 as U8", "1u8 + 41u16",
                                  "counter.n", "allocate()", "unsafe { vendor::touch() }",
                                  "loop {}", "call(\"" + "0"*64 + "\", \"" + ids["claim"] + "\")")):
            refuse(f"expr-{i}", constructor(ids, f"n: {expr}, other: 5u8"))
        refuse("portable", {k: v for k, v in constructor(ids, FIRST).items() if k not in ("arch", "os")})
        additional = claim(5)
        additional["rules"].append({"kind": "requires", "predicate": "false"})
        w = apply(client, w, "conditional", additional)
        refuse("precondition", constructor(ids, FIRST, provided_contract=w["identities"]["claim"]))
        w = apply(client, w, "correct", constructor(ids, FIRST))
        first = w["identities"]["init"]
        refuse("unknown", slot(ids, "0" * 64))
        refuse("stale-contract", slot(dict(ids, claim=ids["empty"]), first))
        w = apply(client, w, "new-claim", claim(6))
        changed = dict(ids, claim=w["identities"]["claim"])
        w = apply(client, w, "new-constructor", constructor(changed, SECOND))
        refuse("stale-provider", slot(ids, w["identities"]["init"]))
        # Exact same field widths and guarantee, but no copy authority.
        w = apply(client, w, "owned", {"op": "put_structure", "id": "state",
                  "name": OWNER + ".Owned", "parents": [], "copy_policy": "forbidden",
                  "fields": [{"name": k, "type": "U8"} for k in ("n", "other")]}, *layouts())
        owned = dict(ids, state=w["identities"]["state"])
        refuse("wrong-type", slot(owned, first))
        w = apply(client, w, "owned-function", constructor(owned, FIRST))
        refuse("noncopy", slot(owned, w["identities"]["init"]))
        w = apply(client, w, "false", constructor(changed, FIRST))
        wrong = w["identities"]["init"]
        refuse("false-claim", slot(changed, wrong))
        reply = client.call("verify_workspace", scope(w))
        assert not reply["report"]["ok"]
        rows = reply["report"]["report"]["record_result_checks"]
        assert any(r["implementation_hash"] == wrong and r["status"] == "REJECTED" for r in rows)
        client.call("commit_workspace", scope(w), succeeds=False)


def exercise(binary, root, store, damage):
    refusals(binary, root, store)
    with session(binary, root / "source", store) as client:
        w, ids = prepare(client)
        w, first = initialize(client, w, ids, FIRST)
        ids.update(w["identities"], init=first)
        w = apply(client, w, "shared", slot(ids, first, "shared"))
        initial = [(ids, 5)]
        original = inspect(client, w, initial, {first}, 3)
        assert inspect(client, w, initial, set(), 0) == original
        old = publish(client, w)
        before = tables(client)
        w = client.call("open_workspace", {"package_name": OWNER})
        w = apply(client, w, "different-guarantee", claim(6))
        changed = dict(ids, claim=w["identities"]["claim"])
        w, second = initialize(client, w, changed, SECOND, previous=ids["counter"])
        changed.update(w["identities"], init=second)
        assert first != second and ids["counter"] != changed["counter"]
        expected = initial + [(changed, 6)]
        evidence = inspect(client, w, expected, {second}, 2)
        assert evidence[:1] == original and evidence[0]["query"] != evidence[1]["query"]
        updated = publish(client, w)
        assert old["version_hash"] != updated["version_hash"]
        after = tables(client)
        assert len(after["verification_runs"]) == 6
        assert before["verification_obligations"].keys().isdisjoint(after["verification_obligations"])
        assert after["functions"][first]["providedContractHash"] == ids["claim"]
        assert after["functions"][second]["providedContractHash"] == changed["claim"]
        assert before["functions"].items() <= after["functions"].items()
        assert len(after["versions"]) == 1 and ids["counter"] not in after["static_variables"]
        assert len(after["static_variables"]) == sum("certificate" in run for run in after["verification_runs"].values()) == 2
        clean = git_recovery(root, updated)
    for restart in (False, True):
        with session(binary, root / "target", store) as client:
            if not restart:
                loaded = client.call("import_package", {"path": str(clean / OWNER)})
                assert loaded["version_hash"] == updated["version_hash"]
            assert tables(client) == after
            w = client.call("open_workspace", {"package_name": OWNER})
            assert inspect(client, w, expected, set(), 0 if restart else 3, after) == evidence
            assert inspect(client, w, expected, set(), 0, after) == evidence
            if restart:
                built = client.call("build_package", {"package_name": OWNER, "target": "linux-x86_64"})
                assert subprocess.run([built["artifact"]]).returncode == 9
    bad = root / "bad"
    subprocess.run([damage, clean / OWNER, bad], check=True)
    with session(binary, root / "repair", store) as client:
        client.call("import_package", {"path": str(bad)})
        w = client.call("open_workspace", {"package_name": OWNER})
        assert inspect(client, w, expected, {first, second}, 5) == evidence
    return dict(previous=old["version_hash"], current=updated["version_hash"], projections=evidence)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--damage", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        a, b = [exercise(args.binary.resolve(), Path(tmp) / store, store, args.damage) for store in ("file", "sqlite")]
        assert a == b
        print(json.dumps(a, sort_keys=True, indent=2))
