"""Offline oracle for the frozen MCP runs. Does not import either runner."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import gzip
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FREEZE = "ceee1a49d8e4e4f3e864b4ca3234a1d9a09e6710"
SERVER = "8d9fbe8a964f6f3f4907c5c78fa5e8f4d1492c6a8af062e4668ec1c7b92ff07a"
KINDS = ("borrow", "invalid", "same", "projected")
CASES = ["1", "2"] + [p + "_" + k for p in ("first", "second") for k in KINDS]


def content(call):
    r = call["result"]
    return r["structuredContent"] if "structuredContent" in r else json.loads(r["content"][0]["text"])


def native(row, package, ids, kind, extended):
    commit, imported, built = map(content, row["calls"][3:])
    assert commit["snapshot_id"] == imported["snapshot_id"] == built["snapshot_id"]
    assert row["calls"][4]["arguments"] == {"path": commit["package_path"]}
    assert row["calls"][5]["arguments"] == {"snapshot_id": commit["snapshot_id"],
                                           "target": "linux-x86_64", "optimize": False}
    assert built["verification_status"] == "unchecked"
    for key in ("make", "advance", "handoff"):
        assert built["exports"][package + "." + key] == "llmlang_source_" + ids[key]
    probes = row["probes"]
    assert set(probes) == {"positive", "moved", "nominal"}
    for name, probe in probes.items():
        result = probe["compile"]
        assert "llmlang_native=" + built["artifact"] in result["command"]
        base = ("fn main() { let mut old = llmlang_native::llmlang_source_" + ids["make"] +
                "(); let mut new = llmlang_native::llmlang_source_" + ids["handoff"] + "(old); ")
        if name == "positive":
            tail = 'println!("{:?}", (new.phase, new.credit' + (", new.sentinel" if extended else "") + "));"
            assert result["exit"] == probe["run"]["exit"] == 0
            assert probe["run"]["stdout"] == ("(1, 7, 31)\n" if extended else "(1, 7)\n")
        else:
            var = "old" if name == "moved" else "new"
            tail = "llmlang_native::llmlang_source_" + ids["advance"] + f"(&mut {var});"
            codes = [x["code"]["code"] for x in map(json.loads, result["stderr"].splitlines()) if x.get("code")]
            expected = ["E0382"] if var == "old" else ["E0308"] if kind == "projected" else []
            assert codes == expected and result["exit"] == int(bool(expected))
        assert probe["source"] == base + tail + " }\n"


def state(report, failures, ids, pin, kind, reads, writes):
    impl = ids["handoff"]
    checks = [x for x in report["state_mutation_checks"] if x["implementation_hash"] == impl]
    for fail in failures:
        ev, fn = fail["evidence"], fail["function"]
        assert ev["implementation_hash"] == fn["impl_hash"] == impl
        assert ev["check_boundary"] == "operation_exit" and ev["rule_kind"] == "invariant"
    if kind in ("borrow", "invalid"):
        observation, call, exit_check = checks
        for step in checks:
            assert step["struct_impl_hash"] == ids["open"] and step["contract_hash"] == ids["open_rule"]
        for step in (observation, call):
            assert step["callee_impl_hash"] == pin and step["required_contract_hash"] == ids["plain"]
            assert step["status"] == "VERIFIED"
        assert observation["check_boundary"] == "observation"
        assert call["check_boundary"] == exit_check["check_boundary"] == "operation_exit"
        assert call["reads"] == exit_check["reads"] == reads and call["writes"] == writes
        assert exit_check["writes"] == writes + ([["credit"]] if kind == "invalid" else [])
        assert exit_check["status"] == report["status"]
        if kind == "invalid":
            failure, = failures
            assert failure["evidence"] == exit_check and failure["kind"] == "state-contract-on-mutation"
            assert 0 <= exit_check["before"]["credit"] <= 9 and exit_check["before"]["phase"] in (0, 1)
            assert exit_check["after"]["phase"] == 1 and exit_check["after"]["credit"] == 10
        return
    assert not checks and all(x["implementation_hash"] != impl for x in report["state_construction_checks"])
    result = "open" if kind == "same" else "sealed"
    subjects = []
    for failure in failures:
        assert failure["kind"] == "unsupported-state-contract"
        sig = failure["function"]["function_signature"]["typed_signature"]
        assert sig["parameters"] == [{"name": "owner", "type": {"struct_impl_hash": ids["open"]}}]
        assert sig["result"] == {"struct_impl_hash": ids[result]}
        ev = failure["evidence"]
        name = "open" if ev["struct_impl_hash"] == ids["open"] else "sealed"
        assert ev["struct_impl_hash"] == ids[name] and ev["contract_hash"] == ids[name + "_rule"]
        if "callee_impl_hash" in ev:
            assert ev["callee_impl_hash"] == pin and ev["required_contract_hash"] == ids["plain"]
            assert ev["reason"] == "the verifier cannot track contracted state across this call"
            subjects.append("call-" + name)
        else:
            assert ev["reason"] == "the verifier has no model for the required structure state checks"
            subjects.append(name)
    assert sorted(subjects) == sorted(["call-open", "open"] + (["sealed"] if result == "sealed" else []))


def audit(data, seed):
    assert data["revision"] == FREEZE and data["server"] == SERVER and data["seed"] == seed
    roster = [(l, m, c) for l in ("compact", "extended") for m in ("both", "none") for c in CASES]
    rows = data["trials"]
    assert [(r["layout"], r["mask"], r["case"]) for r in rows] == roster
    operations = [r["calls"][1]["arguments"]["operations"] for r in rows]
    assert sha256(json.dumps(operations, sort_keys=True).encode()).hexdigest() == (
        "a4a79a687a4487cc73366d1abc445e35a9d2ab90f04b435c5a5c1403e81c5e88")
    counts = Counter()
    for (layout, mask, case), row in zip(roster, rows):
        package = f"handoff_{layout}_{mask}"
        extended = layout == "extended"
        kind = case.split("_")[-1]
        owned = kind in ("same", "projected")
        build = owned and mask == "none"
        expected = ("NO_OBLIGATIONS" if mask == "none" else "UNSUPPORTED" if owned else
                    "REJECTED" if kind == "invalid" else "VERIFIED")
        refused = expected in ("REJECTED", "UNSUPPORTED")
        calls = row["calls"]
        assert [x["method"] for x in calls] == [
            "create_package" if case == "1" else "open_workspace", "apply_change_set",
            "verify_workspace", "commit_workspace"] + (["import_package", "build_package"] if build else [])
        assert [i for i, x in enumerate(calls) if x["result"].get("isError")] == ([3] if refused else [])
        ws, saved, verify, commit = map(content, calls[:4])
        args = calls[1]["arguments"]
        assert ws["workspace_id"] == args["workspace_id"] == saved["workspace_id"] == verify["workspace_id"]
        assert calls[2]["arguments"] == calls[3]["arguments"] == {
            "workspace_id": saved["workspace_id"], "expected_revision": saved["revision"]}
        assert saved["revision"] == verify["revision"] and saved["package"] == package
        report = verify["report"]["report"]
        assert report["status"] == expected
        if refused:
            assert commit["code"] == "VerificationFailed"
            assert commit["verification"]["failures"] == verify["failures"]
            assert commit["verification"]["report"]["report"]["status"] == expected
        else:
            assert not verify["failures"] and commit["version"] == case
        ops = args["operations"]
        if case == "1":
            ids = dict(saved["identities"])
            records = [x for x in ops if x["op"] == "put_structure"]
            assert [x["name"] for x in records] == [package + ".Open", package + ".Sealed"]
            for record in records:
                assert record["copy_policy"] == "forbidden"
                fields = (["sentinel"] if extended else []) + ["phase", "credit"]
                assert record["fields"] == [{"name": f, "type": "I64"} for f in fields]
                assert record.get("contract_hash") == ({"local": record["id"] + "_rule"} if mask == "both" else None)
            assert ids["open"] != ids["sealed"]
            assert ops[-3]["canonical_body"] == "{ self.phase = 1i64; }"
            parent = commit["snapshot_id"]
            continue
        assert ws["base_snapshot"] == calls[0]["arguments"]["snapshot_id"] == parent
        if case == "2":
            assert ops[-1]["expected_implementation"] == ids["advance"]
            assert ops[-1]["interface"] == ids["advance_api"]
            assert ops[1]["canonical_body"] == "{ self.credit = self.credit; self.phase = 1i64; }"
            ids["second"] = saved["identities"]["second"]
            assert ids["second"] != ids["advance"]
            parent = commit["snapshot_id"]
            continue
        assert row["parent_intact"]
        ids["handoff"] = saved["identities"]["handoff"]
        exports = {x["name"]: x["impl_hash"] for x in saved["exports"]}
        assert exports == {"make": ids["make"], "advance": ids["second"], "handoff": ids["handoff"]}
        second = case.startswith("second_")
        pin = ids["second" if second else "advance"]
        source = (PLAN[kind]["canonicalBody"].replace("@PACKAGE@", package).replace("@PIN@", pin)
                  .replace("@RULE@", ids["plain"]).replace("@SENTINEL@", "sentinel: entry.sentinel," if extended else ""))
        opened = f"Structure<{package}.Open>"
        target = opened if kind == "same" else f"Structure<{package}.Sealed>"
        signature = (f"(owner: {opened}) -> {target}" if owned else
                     '(self: {"borrow":"exclusive","type":"' + opened + '"}) -> Unit')
        assert ops[1] == {"op": "put_function", "id": "handoff", "signature": signature,
                          "canonical_body": source, "provided_contract": ids["plain"]}
        if mask == "both":
            reads = [["credit"]] if second else []
            state(report, verify["failures"], ids, pin, kind, reads, reads + [["phase"]])
        else:
            assert not report.get("state_mutation_checks")
        if build:
            native(row, package, dict(ids, advance=ids["second"]), kind, extended)
        counts[expected] += 1
    return counts


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE
    for seed in ("37", "91"):
        data = json.loads(gzip.decompress((root / (seed + ".json.gz")).read_bytes()))
        print(seed, audit(data, seed))
        for mutation in ("omit", "duplicate", "stale", "subject", "verdict"):
            copy = deepcopy(data)
            rows = copy["trials"]
            if mutation == "omit":
                rows.pop()
            elif mutation == "duplicate":
                rows[1] = rows[0]
            elif mutation == "stale":
                copy["revision"] = PLAN["baseline"]
            elif mutation == "subject":
                rows[4]["calls"][0]["arguments"]["snapshot_id"] = "wrong"
            else:
                content(rows[4]["calls"][2])["report"]["report"]["status"] = "VERIFIED"
            try:
                audit(copy, seed)
            except AssertionError:
                continue
            raise AssertionError(mutation)
