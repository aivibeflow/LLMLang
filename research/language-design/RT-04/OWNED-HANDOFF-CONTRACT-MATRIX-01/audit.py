"""Reconstruct scoped verdicts from recorded requests, responses and native outputs."""
import argparse
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())


def endpoint(row, name):
    matches = [call for call in row["calls"] if call["method"] == name]
    assert len(matches) <= 1, (row, name)
    return matches[0] if matches else None


def response(call):
    if call is None:
        return None
    envelope = call["result"]
    if "structuredContent" in envelope:
        return envelope["structuredContent"]
    return json.loads(envelope["content"][0]["text"])


def succeeded(call):
    return call is not None and not call["result"].get("isError", False)


def check(evidence):
    assert evidence["baseline"] == PLAN["baseline"] and "interruption" not in evidence
    root = HERE.parents[3]
    base = HERE.relative_to(root)
    frozen = evidence["head"]
    assert frozen == "caea497abdbb04aa79c143f4711c3cc1613bb7f3"
    for name, expected in evidence["inputs_sha256"].items():
        source = subprocess.check_output(["git", "-C", root, "show", f"{frozen}:{base / name}"])
        assert sha256(source).hexdigest() == expected, name
    rows = {(row["layout"], row["mask"], row["case"]): row for row in evidence["trials"]}
    assert len(rows) == len(evidence["trials"]), "duplicate trial"
    expected = set()
    summary = {}
    for layout in PLAN["representations"]:
        for mask, contracts in PLAN["contract_masks"].items():
            roster = ["1", "2", "projected", "constant", "invalid"]
            if "Sealed" in contracts:
                roster += ["factory_constant", "factory_invalid"]
            if mask == "none":
                roster += ["wrong"]
            for name in roster:
                expected.add((layout, mask, name))
                row = rows[layout, mask, name]
                applied = endpoint(row, "apply_change_set")
                verified = endpoint(row, "verify_workspace")
                committed = endpoint(row, "commit_workspace")
                native = row.get("native", {})
                verify = response(verified)
                report = verify["report"]["report"] if succeeded(verified) else {}
                status = report.get("status")
                commit = response(committed)
                saved = response(applied)
                open_call = endpoint(row, "open_workspace")
                identities = saved["identities"] if succeeded(applied) else {}
                function = next(op for op in applied["arguments"]["operations"]
                                if op["op"] == "put_function" and op["id"] in
                                ("advance", "second", "wrong", "handoff"))
                implementation = identities.get(function["id"])
                assert isinstance(function["canonical_body"], str) and "signature" in function
                if name != "1":
                    parent = rows[layout, mask, "1" if name == "2" else "2"]
                    assert open_call["arguments"]["snapshot_id"] == response(
                        endpoint(parent, "commit_workspace"))["snapshot_id"], "wrong parent subject"
                if succeeded(applied):
                    assert verified["arguments"] == committed["arguments"], "verification/publication mismatch"
                    assert verified["arguments"]["workspace_id"] == saved["workspace_id"], "wrong workspace"
                if name in ("1", "2"):
                    assert succeeded(committed), (layout, mask, name, status)
                    assert status == ("VERIFIED" if contracts else "NO_OBLIGATIONS")
                    if "Open" in contracts:
                        effects = [check for check in report["state_mutation_checks"]
                                   if check["implementation_hash"] == implementation]
                        expected_reads = [["credit"]] if name == "2" else []
                        expected_writes = [["credit"], ["phase"]] if name == "2" else [["phase"]]
                        assert len(effects) == 1 and effects[0]["status"] == "VERIFIED"
                        assert effects[0]["reads"] == expected_reads and effects[0]["writes"] == expected_writes
                    if name == "2":
                        first = response(endpoint(rows[layout, mask, "1"], "apply_change_set"))["identities"]
                        bind = next(op for op in applied["arguments"]["operations"] if op["op"] == "bind")
                        assert bind["interface"] == first["advance_api"]
                        assert bind["expected_implementation"] == first["advance"] != implementation
                else:
                    assert row["prior_snapshot_intact"]
                    assert row["candidate_directory_exists"] == succeeded(committed), "publication mismatch"
                    if name == "wrong":
                        assert succeeded(committed) and status == "NO_OBLIGATIONS"
                        previous = response(endpoint(rows[layout, mask, "2"], "apply_change_set"))
                        old, = [item for item in previous["exports"] if item["name"] == "advance"]
                        new, = [item for item in saved["exports"] if item["name"] == "advance"]
                        assert old["interface_hash"] == new["interface_hash"]
                        assert old["impl_hash"] != new["impl_hash"] == implementation
                        assert ".Sealed>" in function["signature"]
                    if name == "factory_constant":
                        assert succeeded(committed) and status == "VERIFIED", (layout, mask, name, status)
                    if name == "factory_invalid":
                        assert not succeeded(committed) and status == "REJECTED", (layout, mask, name, status)
                    if name.startswith("factory_"):
                        construction, = [item for item in report["state_construction_checks"]
                                         if item["implementation_hash"] == implementation]
                        assert construction["status"] == status
                        expected_state = {"credit": 7, "phase": int(name == "factory_constant")}
                        if layout == "extended":
                            expected_state["sentinel"] = 31
                        assert construction["state"] == expected_state
                    if name in ("projected", "constant", "invalid"):
                        if not contracts:
                            assert succeeded(committed) and status == "NO_OBLIGATIONS"
                        if name == "invalid" and "Sealed" in contracts:
                            assert not succeeded(committed), "false destination invariant published"
                        if contracts:
                            assert status == "UNSUPPORTED" and commit["code"] == "VerificationFailed"
                            assert all(item["implementation_hash"] != implementation for item in
                                       report["state_construction_checks"] + report["state_mutation_checks"])
                        if succeeded(committed):
                            imported = response(endpoint(row, "import_package"))
                            assert imported["snapshot_id"] == commit["snapshot_id"], "wrong import subject"
                            assert endpoint(row, "build_package")["arguments"]["snapshot_id"] == commit["snapshot_id"]
                            assert response(endpoint(row, "build_package"))["snapshot_id"] == commit["snapshot_id"]
                            assert "positive" in native["probes"], "missing native control"
                            positive = native["probes"]["positive"]
                            assert positive["compile"]["exit"] == positive["run"]["exit"] == 0
                            values = [0 if name == "invalid" else 1, 7]
                            values += [31, 24] if layout == "extended" else [-1, 16]
                            assert list(map(int, positive["run"]["stdout"].split())) == values
                            if name == "projected":
                                for label, code in {"moved": "E0382", "nominal": "E0308"}.items():
                                    process = native["probes"][label]["compile"]
                                    diagnostics = [json.loads(line) for line in process["stderr"].splitlines()]
                                    codes = [row["code"]["code"] for row in diagnostics
                                             if row.get("level") == "error" and row.get("code")]
                                    assert process["exit"] != 0 and codes == [code], (label, codes)
                failures = verify.get("failures", []) if isinstance(verify, dict) else []
                scoped = [failure for failure in failures
                          if failure.get("evidence", {}).get("implementation_hash") == implementation]
                if name in ("projected", "constant", "invalid") and contracts:
                    declared = {item["name"].rsplit(".", 1)[1]: item["struct_impl_hash"]
                                for item in saved["structure_bindings"]}
                    assert sorted(item["evidence"]["struct_impl_hash"] for item in scoped) == \
                           sorted(declared[contract] for contract in contracts)
                    for failure in scoped:
                        assert failure["kind"] == "unsupported-state-contract"
                        exact = failure["function"]["function_signature"]["typed_signature"]
                        assert exact["parameters"] == [{"name": "owner",
                                                        "type": {"struct_impl_hash": declared["Open"]}}]
                        assert exact["result"] == {"struct_impl_hash": declared["Sealed"]}
                summary["/".join((layout, mask, name))] = {
                    "apply": "accepted" if succeeded(applied) else response(applied)["code"],
                    "verify": status,
                    "commit": "published" if succeeded(committed) else (commit or {}).get("code"),
                    "failure_subjects": [item["evidence"]["struct_impl_hash"] for item in scoped],
                    "native": {name: probe["run"]["stdout"].strip() if "run" in probe else probe["compile"]["exit"]
                               for name, probe in native.get("probes", {}).items()}
                }
    assert rows.keys() == expected, "wrong trial roster"
    return summary


def run_controls(evidence):
    def must_refuse(mutator):
        changed = deepcopy(evidence)
        mutator(changed["trials"])
        try:
            check(changed)
        except (AssertionError, KeyError):
            return True
        raise AssertionError("audit accepted corrupted evidence")

    def wrong_verdict(rows):
        result = response(endpoint(rows[0], "verify_workspace"))
        result["report"]["report"]["status"] = "REJECTED"

    def wrong_parent(rows):
        endpoint(rows[1], "open_workspace")["arguments"]["snapshot_id"] = "wrong-subject"

    def wrong_obligation(rows):
        row = next(row for row in rows if row["mask"] == "source" and row["case"] == "constant")
        failure, = response(endpoint(row, "verify_workspace"))["failures"]
        failure["evidence"]["struct_impl_hash"] = "wrong-record"

    return {"omitted": must_refuse(lambda rows: rows.pop()),
            "duplicated": must_refuse(lambda rows: rows.append(rows[0])),
            "changed_verdict": must_refuse(wrong_verdict),
            "wrong_subject": must_refuse(wrong_parent),
            "wrong_obligation_subject": must_refuse(wrong_obligation)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    with gzip.open(args.raw, "rt") as archive:
        evidence = json.load(archive)
    print(json.dumps({"trials": check(evidence), "audit_controls": run_controls(evidence)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
