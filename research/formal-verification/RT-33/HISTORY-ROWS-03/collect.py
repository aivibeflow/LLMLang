"""One fixed-order pair. Preserve the partial transcript on any failure."""
import gzip
import json
import os
from pathlib import Path
import runpy
import shutil
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "HISTORY-ROWS-02"
helpers = runpy.run_path(str(PRIOR / "control.py"))
from boolean_replay_target import TYPED, Subject, connect_http, daemon, verify_replay

git, sha, log, row, check = (helpers[k] for k in ("git", "sha", "log", "row", "check"))
audit = helpers["audit"]
cfg = audit["read"]((HERE / "manifest.json").read_bytes())
subjects = helpers["subjects"]
packages = helpers["PACKAGES"]


def basis():
    """Bind the fixed edit's contexts, never reuse its prior run IDs."""
    with gzip.open(PRIOR / "evidence/raw.jsonl.gz") as f:
        publication = audit["one"](e["publication"] for e in map(audit["read"], f) if "publication" in e)
    pins = audit["read"]((PRIOR / "evidence/audit.json").read_bytes())["pins"]
    return {n: audit["one"](o for o in publication["verification_obligations"]
                            if o["obligationHash"] == pins[n]["obligation_hash"])
            for n in cfg["domains"]}


def run(arm, client, state, expected):
    send = client.request
    calls = 0
    last = None

    def capture(method, **params):
        nonlocal calls, last
        calls += 1
        log(arm=arm["name"], call=calls, method=method, params=params)
        start = time.monotonic_ns()
        last = send(method, **params)
        log(arm=arm["name"], call=calls, ns=time.monotonic_ns()-start, reply=last)
        return last

    client.request = capture

    def tool(name, **args):
        return audit["successful"](client.call_tool(name, args))

    for pkg in cfg["imports"]:
        snapshot = tool("import_package", path=str(packages / pkg))["snapshot_id"]
        check(snapshot == audit["read"]((packages / pkg / "package.json").read_bytes())["snapshot_id"], "import")
    opened = tool("open_workspace", snapshot_id=snapshot)
    wid = opened["workspace_id"]
    check(opened["base_snapshot"] == snapshot and opened["revision"] == 0, "workspace")
    edit = tool("apply_change_set", workspace_id=wid, expected_revision=0,
                operations=cfg["positive"], idempotency_key="history03")
    version = cfg["positive"][0]["version"]
    dest = state / "packages" / "stdlib" / version
    check(edit["revision"] == 1 and edit["version"] == version and not dest.exists(), "edit")
    args = dict(workspace_id=wid, expected_revision=1)
    issued = tool("verify_workspace", **args)
    discovery = tool("verify_workspace", **args)
    old = {r["runId"] for r in audit["read"]((packages / "stdlib/verification_runs.json").read_bytes())}
    old.update(p["run_id"] for p in audit["read"]((PRIOR / "evidence/audit.json").read_bytes())["pins"].values())
    live = {}
    for n, rows in cfg["domains"].items():
        s, obligation = subjects[n], expected[n]
        impl = s["implementation"]
        fresh = row(issued, impl)
        key = helpers["key"](s, s["wire"])
        check(issued["report"]["ok"] is True and fresh["solver_check"] is True and fresh["status"] == "VERIFIED"
              and fresh["certificate_evidence"]["source"] == "generated" and "verification_run_reuse" not in fresh
              and fresh["history_query_digest"] == key, "issuance")
        audit["validate_certificate"](fresh["checked_certificate"], bytes(s["payload"]), key, rows)
        reuse = row(discovery, impl)["verification_run_reuse"]
        rid = reuse["run_id"]
        check(rid not in old and issued["run_ids"].count(rid) == 1 and obligation["callerImplHash"] == impl
              and obligation["obligationHash"] == reuse["obligation_hash"], "fresh identity")
        live[n] = Subject(**s["manifest"], run_id=rid, obligation_hash=obligation["obligationHash"],
                          verification_context_hash=obligation["verificationContextHash"], implementation=impl)

    def replay(report, bounded):
        check(report["workspace_id"] == wid and report["revision"] == 1 and report["report"]["ok"] is True, "report")
        stats = report["cache_stats"]
        check(stats.get("boolean_history_rows") == cfg["history_rows"] if bounded else
              "boolean_history_rows" not in stats, "meter")
        for n, pin in live.items():
            r = row(report, pin.implementation)
            reuse, ev = r["verification_run_reuse"], r["certificate_evidence"]
            s = subjects[n]
            key = helpers["key"](s, s["wire"])
            check(r["status"] == "VERIFIED" and r["solver_check"] is False and reuse["run_id"] == pin.run_id
                  and reuse["obligation_hash"] == pin.obligation_hash and reuse["certificate_rechecked"] is True
                  and reuse["solver_check_avoided"] is True and ev["source"] == "replayed"
                  and ev["query_digest"] == r["history_query_digest"] == key, "recheck")
            audit["validate_certificate"](r["checked_certificate"], bytes(s["payload"]), key, cfg["domains"][n])

    def stored():
        uri = f"llmlang://workspace/{wid}/verification/1"
        entry = audit["one"](capture("resources/read", uri=uri)["contents"])
        check(entry["uri"] == uri, "resource")
        return audit["read"](entry["text"])

    def observe(before):
        check(audit["compact"](stored()) == audit["compact"](before), "stored report changed")
        view = tool("inspect_workspace", workspace_id=wid)
        check(view["state"] == "open" and view["revision"] == 1 and not dest.exists(), "workspace")
        return audit["compact"](view)

    replay(discovery, False)
    previous = discovery
    baseline = observe(previous)
    for step in arm["steps"]:
        name, typed, rows, limit, outcome = cfg["limits"][step]
        result = verify_replay(client, wid, 1, live[name], subjects[name]["wire"],
                               query=TYPED[name] if typed else None, rows=rows, history_rows=limit)
        log(arm=arm["name"], step=step, client=result)
        if outcome == "unsat":
            previous = audit["successful"](last)
            replay(previous, True)
            check(result["status"] == outcome and result["history_rows"] == limit and result["rows"] == rows,
                  "client recovery")
        else:
            check(result == dict(status="refused", code=outcome) and last["isError"] is True
                  and "structuredContent" not in last, "wrong refusal")
        if step != "aggregate":
            check(observe(previous) == baseline, "workspace view changed")

    check(audit["compact"](stored()) == audit["compact"](previous), "report changed before commit")

    commit = tool("commit_workspace", **args)
    final = stored()
    replay(final, False)
    view = tool("inspect_workspace", workspace_id=wid)
    check(commit["package_path"] == str(dest) and view["state"] == "committed"
          and view["version"] == commit["version"] == version and view["revision"] == commit["revision"] == 1
          and commit["cache_stats"] == final["cache_stats"], "commit")
    published = {k: audit["read"]((dest / (k + ".json")).read_bytes())
                 for k in ("package", "verification_runs", "verification_obligations")}
    log(arm=arm["name"], publication=published)
    check(commit["snapshot_id"] == view["snapshot_id"] == published["package"]["snapshot_id"]
          and published["package"]["selection"]["version"] == version, "publication")
    for n, pin in live.items():
        record = audit["one"](r for r in published["verification_runs"] if r["runId"] == pin.run_id)
        obligation = audit["one"](o for o in published["verification_obligations"]
                                  if o["obligationHash"] == pin.obligation_hash)
        check(obligation == expected[n] and record["obligationHash"] == pin.obligation_hash
              and record["status"] == "VERIFIED"
              and record["certificate"] == row(issued, pin.implementation)["checked_certificate"], "published proof")
    check(calls == arm["calls"], "RPC roster")
    return final["report"]["report"]["status"], {p.run_id for p in live.values()}


def main(pin, binary):
    check(__debug__ and Path.cwd() == helpers["ROOT"] and git("rev-parse", "HEAD") == pin
          and git("rev-parse", "HEAD^") == cfg["base"] and not git("status", "--porcelain"), "checkout")
    check(sha(binary) == cfg["server"], "server")
    for p, oid in cfg["inputs"].items():
        check(git("rev-parse", "HEAD:" + p) == oid, p)
    for name, h in cfg["tools"].items():
        check(sha(shutil.which(name)) == h, name)
        if name != "python3":
            check(sha(os.environ[name.upper()]) == h, name)
    log(pin=pin, tree=git("rev-parse", "HEAD^{tree}"), server=sha(binary), manifest=sha(HERE / "manifest.json"))
    expected = basis()
    pair = []
    for arm in cfg["arms"]:
        with tempfile.TemporaryDirectory() as state, daemon(binary, "--state-dir", state) as (url, token):
            with connect_http(url, token=token, timeout=120) as client:
                pair.append(run(arm, client, Path(state), expected))
    check(pair[0][1].isdisjoint(pair[1][1]), "shared run")
    check(pair[0][0] == pair[1][0], "commit divergence")
    log(commit_status=pair[0][0], result="pair-complete")


if __name__ == "__main__":
    main(*sys.argv[1:])
