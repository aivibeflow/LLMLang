"""Verify the exact caller body, provider selection and independently expected boundaries."""
import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from audit import HERE, endpoint, response, succeeded

FROZEN = "3be83e78f8a595b7229898ed4bc89559aa9d5d2e"
FOLLOWUP = json.loads((HERE / "exact-followup.json").read_bytes())


def index(rows):
    result = {(row["layout"], row["mask"], row["case"]): row for row in rows}
    assert len(result) == len(rows)
    return result


def check(evidence):
    assert evidence["head"] == FROZEN and evidence["baseline"] == FOLLOWUP["baseline"]
    assert "interruption" not in evidence
    root = HERE.parents[3]
    for name, value in evidence["inputs_sha256"].items():
        path = HERE.relative_to(root) / name
        original = subprocess.check_output(["git", "-C", root, "show", f"{FROZEN}:{path}"])
        assert sha256(original).hexdigest() == value
    setup = index(evidence["setup"])
    rows = index(evidence["trials"])
    assert len(setup) == 8 and len(rows) == 20
    outcomes = {}
    for layout in FOLLOWUP["layouts"]:
        for mask in FOLLOWUP["masks"]:
            first = response(endpoint(setup[layout, mask, "1"], "apply_change_set"))
            second = setup[layout, mask, "2"]
            rebound = rows[layout, mask, "rebound"]
            edited = response(endpoint(rebound, "apply_change_set"))
            previous = response(endpoint(second, "apply_change_set"))
            assert edited["base_snapshot"] == response(endpoint(second, "commit_workspace"))["snapshot_id"]
            required = first["identities"]["plain"]
            provider = {"Open": previous["identities"]["second"], "Sealed": edited["identities"]["sealed_receiver"]}
            exact_type = {entry["name"].rsplit(".", 1)[1]: entry["struct_impl_hash"]
                          for entry in edited["structure_bindings"]}
            old, = [entry for entry in previous["exports"] if entry["name"] == "advance"]
            new, = [entry for entry in edited["exports"] if entry["name"] == "advance"]
            assert old["interface_hash"] == new["interface_hash"] == first["identities"]["advance_api"]
            assert old["impl_hash"] == provider["Open"] != provider["Sealed"] == new["impl_hash"]
            assert exact_type["Open"] != exact_type["Sealed"]
            assert succeeded(endpoint(rebound, "commit_workspace"))
            base = response(endpoint(rebound, "commit_workspace"))["snapshot_id"]
            for receiver, callee in FOLLOWUP["pairs"]:
                label = f"{receiver.lower()}_to_{callee.lower()}"
                row = rows[layout, mask, label]
                authored = endpoint(row, "apply_change_set")
                assert succeeded(authored) and response(authored)["base_snapshot"] == base
                assert endpoint(row, "open_workspace")["arguments"]["snapshot_id"] == base
                function, = [op for op in authored["arguments"]["operations"] if op["op"] == "put_function"]
                assert f".{receiver}>" in function["signature"]
                assert function["canonical_body"] == f'{{ call("{provider[callee]}", "{required}", &mut *self); }}'
                caller = response(authored)["identities"]["exact_caller"]
                verification = endpoint(row, "verify_workspace")
                verified = response(verification)
                report = verified["report"]["report"]
                commit = endpoint(row, "commit_workspace")
                build = endpoint(row, "build_package")
                assert verification["arguments"] == commit["arguments"]
                assert verification["arguments"]["workspace_id"] == response(authored)["workspace_id"]
                matched = receiver == callee
                assert succeeded(commit) == (matched or mask == "none")
                if succeeded(commit):
                    snap = response(commit)["snapshot_id"]
                    assert response(endpoint(row, "import_package"))["snapshot_id"] == snap
                    assert build["arguments"]["snapshot_id"] == snap
                if matched:
                    assert succeeded(build) and row["artifact_sha256"]
                    assert response(build)["snapshot_id"] == snap
                    if mask == "both":
                        checks = [item for item in report["state_mutation_checks"]
                                  if item["implementation_hash"] == caller and item.get("callee_impl_hash")]
                        ordinary_exit, = [item for item in report["state_mutation_checks"]
                                          if item["implementation_hash"] == caller and not item.get("callee_impl_hash")]
                        assert ordinary_exit["check_boundary"] == "operation_exit"
                        assert len(checks) == 2
                        assert {item["check_boundary"] for item in checks} == {"observation", "operation_exit"}
                        for item in checks:
                            assert item["status"] == "VERIFIED" and item["callee_impl_hash"] == provider[callee]
                            assert item["required_contract_hash"] == required
                            assert item["struct_impl_hash"] == exact_type[receiver]
                        exit_check, = [item for item in checks if item["check_boundary"] == "operation_exit"]
                        assert exit_check["reads"] == ([["credit"]] if callee == "Open" else [])
                        assert exit_check["writes"] == ([["credit"], ["phase"]] if callee == "Open" else [["phase"]])
                        assert [ordinary_exit[key] for key in ("reads", "writes", "status")] == [
                            exit_check[key] for key in ("reads", "writes", "status")]
                elif mask == "none":
                    assert response(build)["code"] == "BuildFailed" and "error[E0308]" in response(build)["message"]
                    assert f"expected mutable reference `&mut Record_{exact_type[callee]}`" in response(build)["message"]
                else:
                    assert build is None and response(commit)["code"] == "VerificationFailed"
                    failures = [item for item in verified["failures"] if item["evidence"]["implementation_hash"] == caller]
                    assert all(item["kind"] == "unsupported-state-contract" for item in failures)
                    assert sorted(item["evidence"]["struct_impl_hash"] for item in failures) == sorted(exact_type.values())
                assert report["status"] == ("NO_OBLIGATIONS" if mask == "none" else
                                            ("VERIFIED" if matched else "UNSUPPORTED"))
                outcomes[f"{layout}/{mask}/{label}"] = {
                    "verification": report["status"],
                    "publication": "published" if succeeded(commit) else response(commit)["code"],
                    "build": "archive" if succeeded(build) else (response(build) or {}).get("code"),
                    "exact_caller": caller, "exact_callee": provider[callee], "required_contract": required}
    return outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    with gzip.open(args.raw, "rt") as archive:
        evidence = json.load(archive)
    print(json.dumps(check(evidence), sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
