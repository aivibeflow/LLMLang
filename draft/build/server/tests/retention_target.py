"""Test publication and independent cold reuse on an isolated historical label."""
import base64
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from mcp_e2e import DRAFT, scope
from package_certificates_target import traced_z3, queries_sent
from verification_maintained_cache import session


def controls(helper, source, out, original):
    selected = [i for i, cert in original.items() if key(cert).startswith(("f4a2464c", "778873ec", "72d66a01"))]
    decimal = [i for i, cert in original.items() if cert["format"] == "llmlang-u64-decimal/v1"]
    assert len(selected) == len(decimal) == 3
    *ids, tables = subprocess.check_output([helper, source, out, *selected, *decimal], text=True).splitlines()
    assert ids == selected + decimal
    meta = json.loads((source / "package.json").read_text())
    del meta["snapshot_id"]
    manifest = json.loads((out / "manifest.json").read_text())
    del manifest["profile"]
    program = dict(meta, manifest=manifest, tables=json.loads(tables))
    wire = json.dumps(["llmlang-server-snapshot/v1", program], ensure_ascii=False, separators=(",", ":"))
    meta["snapshot_id"] = sha256(wire.encode()).hexdigest()
    (out / "package.json").write_text(json.dumps(meta))
    return set(ids)


def evidence(rows):
    return {k: r["certificate"] for k, r in rows.items() if "certificate" in r}


def key(cert):
    return base64.b64decode(cert["payload"], validate=True)[:64].decode()


def exercise(binary, helper, store, root):
    root.mkdir()
    wrapper, logs = traced_z3(root)
    results = {}
    original = {}
    damaged = set()
    source = DRAFT / "packages/stdlib"
    for case in ("issue", "clean", "damaged"):
        if case == "damaged":
            damaged = controls(helper, source, root / "controls", original)
            source = root / "controls"
        state = root / case
        results[case] = {}
        with patch.dict(os.environ, Z3=str(wrapper)), session(binary, state, store) as (c, _):
            for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
                path = source if name == "stdlib" else DRAFT / "packages" / name
                imported = c.call("import_package", {"path": str(path)})
                assert imported["verification_status"] == "unchecked"
            pin = {"snapshot_id": imported["snapshot_id"]}
            before = c.call("inspect_spg", pin)
            args = scope(c.call("open_workspace", pin))
            prior = evidence(before["tables"]["verification_runs"])
            if case == "issue":
                assert len(prior) == 2
                args = scope(c.call("apply_change_set", dict(args, idempotency_key="relabel", operations=[
                    dict(op="set_version", expected_version="0.9.42", version="0.9.42-retention")])))
            else:
                assert original.keys() == prior.keys()
                assert {i for i in prior if prior[i] != original[i]} == damaged
                if damaged:
                    assert any(len(base64.b64decode(prior[i]["payload"])) == 12288 for i in damaged)
                else:
                    assert before == issued
            cold = c.call("verify_workspace", args)
            warm = c.call("verify_workspace", args)
            phases = dict(cold=cold, warm=warm)
            if case == "issue":
                commit = c.call("commit_workspace", args)
                source = Path(commit["package_path"])
                issued = c.call("inspect_spg", {"snapshot_id": commit["snapshot_id"]})
                assert before["tables"]["functions"] == issued["tables"]["functions"]
                original = evidence(issued["tables"]["verification_runs"])
                assert len(original) == 23, (len(original), cold["cache_stats"])
                phases["commit"] = commit
            assert c.call("inspect_spg", pin) == before
        with patch.dict(os.environ, Z3=str(wrapper)), session(binary, state, store) as (c, _):
            assert c.call("inspect_spg", pin) == before
            if case == "issue":
                args = scope(c.call("open_workspace", {"snapshot_id": commit["snapshot_id"]}))
            phases["restart"] = c.call("verify_workspace", args)
        for phase, reply in phases.items():
            stats = reply["cache_stats"]
            counts = [stats["direct_z3_checks_started"], stats["boogie_batches_started"],
                      stats["certificates"]["generated"], stats["certificates"]["replayed"]]
            print(store, case, phase, counts, flush=True)
            results[case][phase] = counts
            if phase != "cold":
                assert counts == [0, 0, 0, 23]
            if phase == "commit":
                continue
            assert reply["report"]["ok"]
            checks = reply["report"]["report"]["sequence_checks"]
            checks = checks + reply["report"]["report"]["record_result_checks"]
            checked = [r for r in checks if "checked_certificate" in r]
            actual = {key(r["checked_certificate"]): r["checked_certificate"] for r in checked}
            assert len(actual) == 23 and actual == {key(v): v for v in original.values()}
            assert all(key(r["checked_certificate"]) == r.get("history_query_digest", r.get("record_equation_key")) for r in checked)
            if phase == "cold" and case == "clean":
                results[case]["new_proofs"] = [
                    {k: v for k, v in row.items() if k not in {"solver", "checked_certificate"}}
                    for row in checked if "record_equation_key" in row or
                    row["history_query_digest"].startswith(("f4a2464c", "778873ec", "72d66a01"))]
            if phase == "cold" and case != "issue":
                hits = {r["verification_run_reuse"]["run_id"]: r for r in checked if "verification_run_reuse" in r}
                assert hits.keys() == original.keys() - damaged
                for i, row in hits.items():
                    reuse = row["verification_run_reuse"]
                    assert reuse["source"] == "package" and reuse["certificate_rechecked"]
                    assert row["checked_certificate"] == original[i] and not row["solver_check"]
                    assert before["tables"]["verification_runs"][i]["obligationHash"] == reuse["obligation_hash"]
                    assert before["tables"]["verification_obligations"][reuse["obligation_hash"]]["callerImplHash"] == row["implementation_hash"]
        sent = queries_sent(logs, before["manifest"])
        expected = set(original) if case == "issue" else damaged
        decimal_wire = "ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11"
        assert sent == {decimal_wire if original[i]["format"] == "llmlang-u64-decimal/v1"
                        else key(original[i]) for i in expected}, sent
        results[case]["queries"] = sorted(sent)
        logs.rename(root / (case + "-inputs"))
        logs.mkdir()
        (root / "results.json").write_text(json.dumps(results, indent=2))
    assert results["issue"]["cold"] == [23, 1, 23, 0]
    assert results["clean"]["cold"] == [0, 1, 0, 23]
    assert results["damaged"]["cold"] == [6, 1, 6, 17]


if __name__ == "__main__":
    executable, mutate, backend, directory = sys.argv[1:]
    exercise(Path(executable).resolve(), Path(mutate).resolve(), backend, Path(directory).resolve())
