"""Offline ordered-pair audit. No collector, client, daemon or solver calls."""
import base64
import gzip
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
DATA = HERE / "evidence"
PRIOR = HERE.parent / "HISTORY-ROWS-02"
common = runpy.run_path(str(PRIOR / "audit.py"))
read, sha, same, only, digest, PKG, FORMAT = (
    common[k] for k in ("read", "sha", "same", "only", "digest", "PKG", "FORMAT"))
PROFILE = "sequence-bool/v1"


def publication_pins(publication, prior, subjects, cfg):
    pins, certs = {}, {}
    for name, size in cfg["domains"].items():
        s = subjects[name]
        m, wire, impl = s["manifest"], s["wire"], s["implementation"]
        same([wire.count("(assert "), 2 ** wire.count("(declare-const ")], [1, size])
        key = digest([FORMAT, m["language_version"], m["language_component_registry_digest"], wire])
        payload = key.encode() + bytes(size)
        same(list(payload), s["payload"])
        cert = dict(format=FORMAT, payload=base64.b64encode(payload).decode())
        run = only(publication["verification_runs"], certificate=cert, status="VERIFIED")
        rid, oid = run["runId"], run["obligationHash"]
        same(rid, digest(["llmlang-verification-run/v2", oid, "VERIFIED", run["toolchainDigest"], run["checkedAt"]]))
        same(only(publication["verification_runs"], runId=rid), run)
        obligation = only(publication["verification_obligations"], obligationHash=oid)
        same(obligation, only(prior["verification_obligations"], obligationHash=oid))
        same(oid, digest(["llmlang-verification-obligation/v1",
                          dict(kind="body_conformance", caller_impl_hash=impl,
                               verification_context_hash=obligation["verificationContextHash"])]))
        same([obligation["kind"], obligation["callerImplHash"]], ["body_conformance", impl])
        pins[name] = dict(format=FORMAT, implementation_hash=impl, obligation_hash=oid,
                          run_id=rid, query_digest=key)
        certs[name] = cert
    return pins, certs


def arm_audit(records, arm, prior, subjects, cfg):
    name = arm["name"]
    publication = records[-1]["publication"]
    pins, certs = publication_pins(publication, prior, subjects, cfg)
    events = iter(records)
    times = []

    def rpc(method, **params):
        index = len(times) + 1
        same(next(events), dict(arm=name, call=index, method=method, params=params))
        e = next(events)
        ns = e["ns"]
        if type(ns) is not int or not 0 <= ns <= 120_000_000_000:
            raise ValueError("RPC time")
        same(e, dict(arm=name, call=index, ns=ns, reply=e["reply"]))
        times.append(ns)
        return e["reply"]

    def tool(operation, error=None, **args):
        reply = rpc("tools/call", name=operation, arguments=args)
        same(reply["isError"], error is not None)
        content, = reply["content"]
        value = read(content["text"])
        if error:
            same("structuredContent" in reply, False)
            same(value["code"], error)
        else:
            same(value, reply["structuredContent"])
        return value

    def stored(expected):
        uri = f"llmlang://workspace/{wid}/verification/1"
        entry, = rpc("resources/read", uri=uri)["contents"]
        same(entry["uri"], uri)
        same(read(entry["text"]), expected)

    def inspect():
        return tool("inspect_workspace", workspace_id=wid)

    def verify(data, fresh=False, metered=False):
        same([data["workspace_id"], data["revision"], data["report"]["ok"]], [wid, 1, True])
        stat = "boolean_history_rows"
        same(stat in data["cache_stats"], metered)
        if metered:
            same(data["cache_stats"][stat], sum(cfg["domains"].values()))
        for n, p in pins.items():
            r = only(data["report"]["report"]["sequence_checks"], kind="body_conformance",
                     implementation_hash=p["implementation_hash"])
            same([r["status"], r["history_query_digest"], r["solver_check"], r["checked_certificate"]],
                 ["VERIFIED", p["query_digest"], fresh, certs[n]])
            same(r["certificate_evidence"], dict(source="generated" if fresh else "replayed",
                 query_digest=p["query_digest"], tools=dict(checker="native-complete-valuation/v1", format=FORMAT)))
            same("verification_run_reuse" in r, not fresh)
            if fresh:
                same(data["run_ids"].count(p["run_id"]), 1)
            else:
                same(r["verification_run_reuse"], dict(run_id=p["run_id"], obligation_hash=p["obligation_hash"],
                     source="local", certificate_rechecked=True, solver_check_avoided=True))

    for pkg in cfg["imports"]:
        sid = read((PKG / pkg / "package.json").read_bytes())["snapshot_id"]
        same(tool("import_package", path="/workspace/history/draft/packages/" + pkg)["snapshot_id"], sid)
    opened = tool("open_workspace", snapshot_id=sid)
    same([opened["base_snapshot"], opened["revision"]], [sid, 0])
    wid = opened["workspace_id"]
    version = cfg["positive"][0]["version"]
    edit = tool("apply_change_set", workspace_id=wid, expected_revision=0, idempotency_key="history03",
                operations=cfg["positive"])
    same([edit["workspace_id"], edit["revision"], edit["version"]], [wid, 1, version])
    scope = dict(workspace_id=wid, expected_revision=1)
    verify(tool("verify_workspace", **scope), fresh=True)
    latest = tool("verify_workspace", **scope)
    verify(latest)
    stored(latest)
    baseline = inspect()
    same([baseline["state"], baseline["revision"], baseline["workspace_id"], baseline["version"],
          baseline["snapshot_id"]], ["open", 1, wid, version, None])
    outcomes = {}
    for step in arm["steps"]:
        n, typed, rows, limit, outcome = cfg["limits"][step]
        pin = pins[n]
        schema = only(rpc("tools/list")["tools"], name="verify_workspace")["inputSchema"]
        gate = schema["properties"]["required_boolean_replay"]
        same(sorted(gate["required"]), sorted(pin))
        same(gate["properties"]["format"], dict(enum=[FORMAT]))
        schema_query = gate["properties"]["query"]
        same(sorted(schema_query["required"]), ["profile", "rows", "wire"])
        same(schema_query["properties"], dict(profile=dict(enum=[PROFILE]), wire=dict(type="string", maxLength=8192),
             rows=dict(type="integer", minimum=0, maximum=256),
             history_rows=dict(type="integer", minimum=0, maximum=4294967295)))
        wire = subjects[n]["wire"]
        query = dict(profile=PROFILE, wire=wire, rows=rows, history_rows=limit)
        success = outcome == "unsat"
        result = tool("verify_workspace", None if success else outcome, **scope,
                      required_boolean_replay=dict(pin, query=query))
        if success:
            verify(result, metered=True)
            latest = result
            local = dict(status="unsat", key=pin["query_digest"], evidence=FORMAT,
                         canonical="\n".join(line.strip() for line in wire.splitlines()), rows=rows,
                         history_rows=limit, workspace_id=wid, revision=1, pin=pin, payload=certs[n]["payload"])
        else:
            local = dict(status="refused", code=outcome)
        same(next(events), dict(arm=name, step=step, client=local))
        outcomes[step] = outcome
        if step != "aggregate":
            stored(latest)
            same(inspect(), baseline)
    stored(latest)
    commit = tool("commit_workspace", **scope)
    uri = f"llmlang://workspace/{wid}/verification/1"
    entry, = rpc("resources/read", uri=uri)["contents"]
    same(entry["uri"], uri)
    final = read(entry["text"])
    verify(final)
    same(final["cache_stats"], commit["cache_stats"])
    view = inspect()
    same([view["state"], view["workspace_id"]], ["committed", wid])
    same(next(events), dict(arm=name, publication=publication))
    same(next(events, None), None)
    meta = publication["package"]
    same([meta["name"], meta["selection"]["version"]], ["stdlib", version])
    same(Path(commit["package_path"]).parts[-3:], ["packages", "stdlib", version])
    for rec in [commit, view]:
        same([rec["snapshot_id"], rec["revision"], rec["version"]], [meta["snapshot_id"], 1, version])
    same(len(times), arm["calls"])
    return dict(workspace=wid, snapshot=meta["snapshot_id"], path=commit["package_path"], pins=pins,
                outcomes=outcomes, commit_status=final["report"]["report"]["status"],
                calls=len(times), rpc_ns=sum(times), max_rpc_ns=max(times))


def main():
    raw = gzip.decompress((DATA / "raw.jsonl.gz").read_bytes())
    same(sha(raw), "5cf2a4b9e46a4ac1e944ee34858b8ced42dc30aeff81a4d1c2294dfa90e746c0")
    for line in (DATA / "SHA256SUMS").read_text().splitlines():
        expected, filename = line.split()
        same(sha(raw if filename == "raw.jsonl" else (DATA / filename).read_bytes()), expected)
    same((DATA / "status").read_text(), "0\n")
    same((DATA / "stderr").read_text(), "")
    manifest = (HERE / "manifest.json").read_bytes()
    same(sha(manifest), "c36cafff227a13977848b2b87915741f3f952ae2f9ca7a22ef74e62cba45216f")
    cfg = read(manifest)
    subjects = read((HERE.parent / "BOOL-WIRE-REFINEMENT-01/service.json").read_bytes())["subjects"]
    with gzip.open(PRIOR / "evidence/raw.jsonl.gz") as stream:
        prior, = (e["publication"] for e in map(read, stream) if "publication" in e)
    old = {r["runId"] for r in prior["verification_runs"]}
    old.update(r["runId"] for r in read((PKG / "stdlib/verification_runs.json").read_bytes()))
    events = list(map(read, raw.splitlines()))
    same(len(events), 101)
    same(events[0], dict(pin="b54465855e2799e0f8cc0a8a426393614df03f47",
                         tree="6d6638b7ff8a9a1e07e2a352b316457211d7c341",
                         manifest=sha(manifest), server=cfg["server"]))
    control, exhaustion = [arm_audit(records, arm, prior, subjects, cfg)
                           for records, arm in zip([events[1:48], events[48:100]], cfg["arms"], strict=True)]
    same(control["commit_status"], exhaustion["commit_status"])
    same(events[-1], dict(result="pair-complete", commit_status=control["commit_status"]))
    for field in ["workspace", "path"]:
        same(control[field] == exhaustion[field], False)
    ids = {p["run_id"] for result in [control, exhaustion] for p in result["pins"].values()}
    same([len(ids), ids.isdisjoint(old)], [4, True])
    print(json.dumps(dict(control=control, exhaustion=exhaustion), sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
