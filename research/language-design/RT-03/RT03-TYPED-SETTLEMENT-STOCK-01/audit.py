"""Reconstruct settlement traces and admission gates from the recorded MCP attempts."""
import argparse
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FOLDER = HERE.relative_to(ROOT)


def blob(revision, name):
    return subprocess.check_output(["git", "show", f"{revision}:{FOLDER / name}"], cwd=ROOT)


def content(call):
    result = call["result"]
    if "structuredContent" in result:
        return result["structuredContent"]
    if "rpc_error" in result:
        return {"message": result["rpc_error"]}
    return json.loads(result["content"][0]["text"])


def ok(call):
    return not call["result"].get("isError", False)


def expected_trace(label):
    if label == "cancel":
        return [10, 20] + [30, 50, 51, 80] + [90]
    before_disposition = [10, 20, 37, 40]
    if label == "consume":
        return before_disposition + [41, 70, 90]
    if label == "retain":
        return before_disposition + [42, 71, 50, 51, 90]
    return None


def audit(receipt):
    frozen = receipt["head"]
    protocol = json.loads(blob(frozen, "protocol.json"))
    assert receipt["baseline"] == protocol["baseline"]
    assert "interruption" not in receipt
    assert subprocess.run(["git", "merge-base", "--is-ancestor", receipt["baseline"], frozen],
                          cwd=ROOT, check=False).returncode == 0
    for name, expected in receipt["inputs_sha256"].items():
        assert sha256(blob(frozen, name)).hexdigest() == expected
    cases = [row["case"] for row in receipt["trials"]]
    base_apply, = [call for call in receipt["setup"] if call["method"] == "apply_change_set"]
    if not ok(base_apply):
        assert not cases and content(base_apply)["code"] == "ValidationFailed"
        assert "complete type descriptor" in content(base_apply)["message"]
        return {"setup": {"stage": "apply_change_set", "code": content(base_apply)["code"],
                          "message": content(base_apply)["message"], "expected": False}}
    assert cases == list(protocol["roster"]), "omitted, duplicate or reordered case"
    base_commit, = [call for call in receipt["setup"] if call["method"] == "commit_workspace"]
    assert ok(base_commit)
    base = content(base_commit)["snapshot_id"]
    put_records = [change for change in base_apply["arguments"]["operations"] if change["op"] == "put_structure"]
    owners = [change for change in put_records if change["name"] == "settlement.Owner"]
    assert len(owners) == 1 and owners[0]["copy_policy"] == "forbidden"
    if "second_amendment" in protocol:
        assert any(change["name"] == "settlement.Buffer" for change in put_records)
        ids = content(base_apply)["identities"]
        assert ids["buffer"] != ids["owner"]
    outcome = {}
    for row in receipt["trials"]:
        label = row["case"]
        opened, *calls = row["calls"]
        assert opened["arguments"] == {"snapshot_id": base} and ok(opened)
        workspace = content(opened)
        if label == "budget":
            request, control = calls
            assert request["method"] == control["method"] == "verify_workspace"
            assert request["arguments"] == control["arguments"] | {"termination_budget": 1}
            assert not ok(request) and "termination_budget" in content(request)["message"]
            assert ok(control)
            outcome[label] = {"stage": "request", "code": content(request).get("code"),
                              "expected": True}
            continue
        applied, *remaining = calls
        assert applied["method"] == "apply_change_set"
        assert applied["arguments"]["workspace_id"] == workspace["workspace_id"]
        if ok(applied):
            verified, committed, *tail = remaining
            assert verified["method"] == "verify_workspace" and committed["method"] == "commit_workspace"
            assert verified["arguments"] == committed["arguments"]
            assert committed["arguments"]["workspace_id"] == content(applied)["workspace_id"]
            verify_status = content(verified).get("report", {}).get("report", {}).get("status")
            if ok(committed):
                loaded, built, = tail
                assert loaded["method"] == "import_package" and ok(loaded)
                assert built["method"] == "build_package"
                subject = content(committed)["snapshot_id"]
                assert loaded["arguments"]["path"] == content(committed)["package_path"]
                assert content(loaded)["snapshot_id"] == built["arguments"]["snapshot_id"] == subject
                last = built
                if ok(built):
                    assert content(built)["snapshot_id"] == subject and row["artifact_sha256"]
            else:
                assert not tail
                last = committed
        else:
            assert not remaining
            verify_status = None
            last = applied
        native = row.get("process")
        expected = expected_trace(label)
        assert expected == protocol["roster"][label]["events"], label
        if native is not None:
            assert ok(last) and last["method"] == "build_package" and expected is not None
        message = content(last).get("message", "") if not ok(last) else ""
        diagnostics = re.findall(r"^error\[(E\d+)\]", message, re.M)
        if expected is not None:
            agrees = (native is not None and native.get("exit") == 0
                      and native["stdout"].split() == list(map(str, expected)) and not native["stderr"])
        elif label in ("expired", "moved"):
            diagnostic = {"expired": "E0597", "moved": "E0382"}[label]
            agrees = diagnostic in diagnostics and not ok(last)
        else:
            agrees = not ok(last) and ("taking only scalar arguments" in message or "offload" in message)
        outcome[label] = {"stage": last["method"], "ok": ok(last), "verification": verify_status,
                          "code": content(last).get("code"), "diagnostics": diagnostics,
                          "diagnostic": message if message and not diagnostics and len(message) < 500 else None,
                          "trace": native, "expected": bool(agrees)}
    return outcome


def controls(receipt):
    if not any(row.get("process") for row in receipt["trials"]):
        return {}
    results = {}

    def check_mutation(label, mutate, row=None):
        altered = deepcopy(receipt)
        mutate(altered["trials"])
        try:
            checked = audit(altered)
        except AssertionError:
            results[label] = True
        else:
            assert row and not checked[row]["expected"], label
            results[label] = True

    def wrong_parent(rows):
        rows[0]["calls"][0]["arguments"]["snapshot_id"] = "wrong-parent"

    def wrong_order(rows):
        rows[0], rows[1] = rows[1], rows[0]

    def wrong_trace(rows):
        row = next(item for item in rows if item["case"] == "retain")
        row["process"]["stdout"] = row["process"]["stdout"].replace("42 71", "71 42")

    def wrong_disposition(rows):
        row = next(item for item in rows if item["case"] == "consume")
        row["process"]["stdout"] = row["process"]["stdout"].replace("41 70", "42 70")

    check_mutation("omitted", lambda rows: rows.pop())
    check_mutation("duplicate", lambda rows: rows.append(rows[0]))
    check_mutation("reordered", wrong_order)
    check_mutation("wrong_snapshot", wrong_parent)
    check_mutation("wrong_trace_order", wrong_trace, "retain")
    check_mutation("wrong_same_status_disposition", wrong_disposition, "consume")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    with gzip.open(args.receipt, "rt") as source:
        receipt = json.load(source)
    print(json.dumps({"cases": audit(receipt), "mutations": controls(receipt)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
