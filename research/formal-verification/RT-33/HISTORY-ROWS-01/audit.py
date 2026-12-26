"""Evaluate the complete two-arm transcript without importing the producer."""
import base64
import copy
import gzip
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
prior = runpy.run_path(str(HERE.parent/"SEQUENCE-REPLAY-01/audit.py"))
check, read, one, compact, successful = (prior[k] for k in ("check", "read", "one", "compact", "successful"))
PKG = Path("draft/packages/stdlib")
VERSION = "0.9.42-history-2e7c224c"


def audit(pin, path):
    tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], text=True).strip()
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    check(head == pin, "revision")
    with gzip.open(path) as raw:
        events = iter([read(line) for line in raw])
    check(next(events) == dict(pin=pin, tree=tree, binary=read((HERE/"manifest.json").read_bytes())["sha256"]),
          "header")
    subjects = read((HERE.parent/"BOOL-WIRE-REFINEMENT-01/service.json").read_bytes())["subjects"]
    runs = read((PKG/"verification_runs.json").read_bytes())
    obligations = read((PKG/"verification_obligations.json").read_bytes())
    cases = {n: prior["inputs"](n, subjects[n], runs, obligations) for n in ("first", "zip")}
    total = sum(c[1] for c in cases.values())
    check(total == 6, "original domains")
    original = list(events)
    result = evaluate(original, cases, total)
    # Re-evaluate only recorded exchanges. No solver or daemon calls in controls.
    def reject(label, changed):
        try:
            evaluate(changed, cases, total)
        except (ValueError, KeyError, StopIteration, TypeError):
            return label
        raise ValueError("accepted altered transcript " + label)

    rejected = [reject("omitted", original[:-1]), reject("duplicate", original + original[-1:])]
    for label in ("stale", "wrong-subject", "wrong-verdict", "leaked-meter", "changed-report"):
        changed = copy.deepcopy(original)
        treatment = [e for e in changed if e["arm"] == "refusal"]
        if label == "stale":
            one(e for e in treatment if e.get("params", {}).get("name") == "commit_workspace")["params"]["arguments"]["expected_revision"] = 0
        elif label == "wrong-subject":
            requests = [e["params"]["arguments"] for e in treatment if e.get("params", {}).get("name") == "verify_workspace"]
            requests[1]["required_boolean_replay"]["run_id"] = cases["first"][2]["run_id"]
        elif label == "wrong-verdict":
            one(e for e in treatment if e.get("subject") == "zip")["result"]["status"] = "unsat"
        else:
            reads = [e["reply"]["contents"][0] for e in treatment if e.get("method") == "resources/read"]
            item = reads[2 if label == "leaked-meter" else 1]
            report = read(item["text"])
            report["cache_stats"]["boolean_history_rows"] = 5
            item["text"] = compact(report)
        rejected.append(reject(label, changed))
    print(json.dumps(dict(result, rejected=rejected)))


def evaluate(transcript, cases, total):
    events = iter(transcript)
    costs, decisions = {}, []

    for arm in ("control", "refusal"):
        def rpc(method, **params):
            e = next(events)
            check(set(e) == {"method", "params", "arm", "reply", "ns"} and e["arm"] == arm
                  and e["method"] == method and compact(e["params"]) == compact(params)
                  and type(e["ns"]) is int and e["ns"] >= 0, "RPC order, arguments or cost")
            costs.setdefault(arm, []).append(e["ns"])
            return e["reply"]

        def tool(name, **args):
            return successful(rpc("tools/call", name=name, arguments=args))

        for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
            package = PKG.parent/name
            imported = tool("import_package", path=str(package.resolve()))
            snapshot = read((package/"package.json").read_bytes())["snapshot_id"]
            check(imported["snapshot_id"] == snapshot, "import")
        opened = tool("open_workspace", snapshot_id=snapshot)
        wid = opened["workspace_id"]
        check(opened["base_snapshot"] == snapshot and opened["revision"] == 0, "workspace")
        edited = tool("apply_change_set", workspace_id=wid, expected_revision=0,
                      idempotency_key="history-rows-01", operations=[
                          dict(op="set_version", version=VERSION, expected_version="0.9.42")])
        check(edited["workspace_id"] == wid and edited["revision"] == 1 and edited["version"] == VERSION, "edit")
        args = dict(workspace_id=wid, expected_revision=1)

        def resource():
            uri = f"llmlang://workspace/{wid}/verification/1"
            entry = one(rpc("resources/read", uri=uri)["contents"])
            check(entry["uri"] == uri, "resource URI")
            return read(entry["text"])

        def replay(data, bounded):
            check(data["workspace_id"] == wid and data["revision"] == 1 and data["report"]["ok"] is True,
                  "revision or verification")
            stats = data["cache_stats"]
            if bounded:
                check(type(stats.get("boolean_history_rows")) is int and stats["boolean_history_rows"] == total,
                      "aggregate reservation")
            else:
                check("boolean_history_rows" not in stats, "commit inherited meter")
            rows = data["report"]["report"]["sequence_checks"]
            for _, count, subject, payload in cases.values():
                row = one(r for r in rows if r.get("verification_run_reuse", {}).get("run_id") == subject["run_id"])
                reuse, ev = row["verification_run_reuse"], row["certificate_evidence"]
                check(row["kind"] == "body_conformance" and row["status"] == "VERIFIED"
                      and row["implementation_hash"] == subject["implementation_hash"]
                      and row["solver_check"] is False and reuse["solver_check_avoided"] is True
                      and reuse["certificate_rechecked"] is True and reuse["obligation_hash"] == subject["obligation_hash"]
                      and ev["source"] == "replayed" and ev["tools"]["format"] == subject["format"]
                      and ev["tools"]["checker"] == "native-complete-valuation/v1"
                      and ev["query_digest"] == row["history_query_digest"] == subject["query_digest"], "wrong replay")
                prior["validate_certificate"](row["checked_certificate"], payload, subject["query_digest"], count)

        def preview(name, budget):
            wire, count, subject, payload = cases[name]
            tools = rpc("tools/list")["tools"]
            schema = one(t for t in tools if t["name"] == "verify_workspace")["inputSchema"]
            req = schema["properties"]["required_boolean_replay"]["properties"]
            query = req["query"]["properties"]
            check(subject["format"] in req["format"]["enum"] and "sequence-bool/v1" in query["profile"]["enum"]
                  and query["history_rows"] == dict(type="integer", minimum=0, maximum=4294967295)
                  and "history_rows" not in req["query"]["required"], "negotiation")
            request = dict(subject, query=dict(profile="sequence-bool/v1", wire=wire, rows=count, history_rows=budget))
            reply = rpc("tools/call", name="verify_workspace", arguments=dict(args, required_boolean_replay=request))
            if budget == total:
                data = successful(reply)
                replay(data, True)
                canonical = re.sub(r" (?=\((?:declare-const|assert) )", "\n", " ".join(wire.split()))
                local = dict(status="unsat", history_rows=total, rows=count, workspace_id=wid, revision=1,
                             key=subject["query_digest"], evidence=subject["format"], canonical=canonical,
                             pin=subject, payload=base64.b64encode(payload).decode())
            else:
                check(reply["isError"] is True and "structuredContent" not in reply
                      and read(one(reply["content"])["text"])["code"] == "BooleanHistoryLimit", "wrong refusal")
                local = dict(status="refused", code="BooleanHistoryLimit")
                data = None
            check(compact(next(events)) == compact(dict(arm=arm, subject=name, typed=name=="first", result=local)),
                  "client outcome")
            return data

        original = preview("first", total)
        check(compact(resource()) == compact(original), "initial report")
        if arm == "refusal":
            preview("zip", total-1)
        check(compact(resource()) == compact(original), "report changed")
        committed = tool("commit_workspace", **args)
        final = resource()
        replay(final, False)
        state = tool("inspect_workspace", workspace_id=wid)
        published = next(events)
        check(published["arm"] == arm and published["package"] == committed["package_path"]
              and committed["revision"] == state["revision"] == 1 and state["state"] == "committed"
              and state["workspace_id"] == wid and committed["version"] == state["version"] == VERSION
              and committed["snapshot_id"] == state["snapshot_id"] == published["metadata"]["snapshot_id"]
              and published["metadata"]["selection"]["version"] == VERSION
              and compact(committed["cache_stats"]) == compact(final["cache_stats"]), "commit identity")
        for _, _, subject, _ in cases.values():
            for field, source, key, target in (("runs", runs, "runId", subject["run_id"]),
                                               ("obligations", obligations, "obligationHash", subject["obligation_hash"])):
                check(one(r for r in published[field] if r[key] == target) ==
                      one(r for r in source if r[key] == target), "published history")
        decisions.append(final["report"]["report"]["status"])
    check(next(events, None) is None and decisions[0] == decisions[1], "roster or status mismatch")
    return dict(status=decisions, rpc_ns=costs, aggregate_rows=total, refusal_rows=total-1)


if __name__ == "__main__":
    audit(*sys.argv[1:])
