"""Post-run, offline transcript audit. No collector, client, daemon or solver imports."""
import base64
import gzip
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "evidence"
PKG = HERE.parents[3] / "draft/packages"
FORMAT = "llmlang-bool-enumeration/v1"


def unique(items):
    obj = dict(items)
    if len(items) != len(obj):
        raise ValueError("duplicate field")
    return obj


def read(text):
    return json.loads(text, object_pairs_hook=unique)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True)


def digest(value):
    return sha(canonical(value).encode())


def same(actual, expected):
    if canonical(actual) != canonical(expected):
        raise ValueError(f"mismatch: {str(actual)[:140]} vs {str(expected)[:140]}")


def only(rows, **fields):
    item, = (r for r in rows if all(r.get(k) == v for k, v in fields.items()))
    return item


def audit(events, cfg, subjects):
    same(len(events), 50)
    same(events[0]["pin"], "f1ffeee8a85128df54a8278a5b9c78a2f9158090")
    same(events[0]["tree"], "c03c405e18acb8651d61dd574bdac17d14176b5a")
    same(events[0]["binary"], "81691767a375ac35de9872d37927cb39bb4c74a497c014daad919ea66b1dbc4e")
    times = []

    def rpc(i, method, **params):
        same(events[i], dict(method=method, params=params))
        elapsed = events[i+1]["ns"]
        if type(elapsed) is not int or not 0 <= elapsed <= 120_000_000_000:
            raise ValueError("RPC duration")
        times.append(elapsed)
        return events[i+1]["reply"]

    def tool(i, name, refused=False, **arguments):
        reply = rpc(i, "tools/call", name=name, arguments=arguments)
        same(reply["isError"], refused)
        content, = reply["content"]
        body = read(content["text"])
        if refused:
            same(body["code"], "RequiredEvidenceMissing")
            same("structuredContent" in reply, False)
        else:
            same(body, reply["structuredContent"])
        return body

    def stored(i, wid):
        uri = f"llmlang://workspace/{wid}/verification/1"
        item, = rpc(i, "resources/read", uri=uri)["contents"]
        same(item["uri"], uri)
        return read(item["text"])

    def edit(i, snapshot, label):
        opened = tool(i, "open_workspace", snapshot_id=snapshot)
        same(opened["base_snapshot"], snapshot)
        same(opened["revision"], 0)
        wid = opened["workspace_id"]
        updated = tool(i+2, "apply_change_set", workspace_id=wid, expected_revision=0,
                       operations=cfg[label], idempotency_key="history02-" + label)
        same([updated["workspace_id"], updated["revision"], updated["version"]],
             [wid, 1, cfg[label][0]["version"]])
        return wid, updated["identities"]

    for i, pkg in enumerate(cfg["imports"]):
        sid = read((PKG / pkg / "package.json").read_bytes())["snapshot_id"]
        same(tool(1 + i*2, "import_package", path="/workspace/history/draft/packages/" + pkg)["snapshot_id"], sid)
    wid, _ = edit(9, sid, "positive")
    scope = dict(workspace_id=wid, expected_revision=1)
    issued = tool(13, "verify_workspace", **scope)
    discovered = tool(15, "verify_workspace", **scope)
    published = events[37]["publication"]
    old = read((PKG / "stdlib/verification_runs.json").read_bytes())
    old_ids = {r["runId"] for r in old}
    pins = {}
    certificates = {}

    def key(s, wire):
        return digest([FORMAT, s["manifest"]["language_version"],
                       s["manifest"]["language_component_registry_digest"], wire])

    # Start from the local publication, independently of discovery and the driver's summary.
    for name, domain in cfg["domains"].items():
        s = subjects[name]
        impl = s["implementation"]
        wire = s["wire"]
        same([wire.count("(assert "), 2**wire.count("(declare-const ")], [1, domain])
        q = key(s, wire)
        cert = dict(format=FORMAT, payload=base64.b64encode(q.encode() + bytes(domain)).decode())
        same(list(base64.b64decode(cert["payload"])), s["payload"])
        run = only(published["verification_runs"], certificate=cert, status="VERIFIED")
        rid, oid = run["runId"], run["obligationHash"]
        same(rid, digest(["llmlang-verification-run/v2", oid, "VERIFIED", run["toolchainDigest"], run["checkedAt"]]))
        same([rid in old_ids, oid == s["obligation_hash"], issued["run_ids"].count(rid)], [False, False, 1])
        same(only(old, runId=s["run_id"])["certificate"], cert)
        o = only(published["verification_obligations"], obligationHash=oid, kind="body_conformance", callerImplHash=impl)
        same(oid, digest(["llmlang-verification-obligation/v1", dict(kind="body_conformance", caller_impl_hash=impl,
                                                                     verification_context_hash=o["verificationContextHash"])]))
        pins[name] = dict(format=FORMAT, implementation_hash=impl, run_id=rid, obligation_hash=oid, query_digest=q,
                          query=dict(profile="sequence-bool/v1", wire=wire, rows=domain, history_rows=sum(cfg["domains"].values())))
        certificates[name] = cert

    def evidence(reply, fresh=False, bounded=False):
        report = reply["report"]
        same([reply["workspace_id"], reply["revision"], report["ok"], report["report"]["status"]],
             [wid, 1, True, "PARTIALLY_VERIFIED"])
        meter = "boolean_history_rows"
        same(meter in reply["cache_stats"], bounded)
        if bounded:
            same(reply["cache_stats"][meter], 6)
        for name, p in pins.items():
            r = only(report["report"]["sequence_checks"], kind="body_conformance", implementation_hash=p["implementation_hash"])
            same([r["solver_check"], r["status"], r["history_query_digest"], r["checked_certificate"]],
                 [fresh, "VERIFIED", p["query_digest"], certificates[name]])
            same(r["certificate_evidence"], dict(query_digest=p["query_digest"], source="generated" if fresh else "replayed",
                                                 tools=dict(format=FORMAT, checker="native-complete-valuation/v1")))
            same("verification_run_reuse" in r, not fresh)
            if not fresh:
                same(r["verification_run_reuse"], dict(run_id=p["run_id"], obligation_hash=p["obligation_hash"],
                                                       certificate_rechecked=True, solver_check_avoided=True, source="local"))

    evidence(issued, fresh=True)
    evidence(discovered)
    for i, name in [(19, "first"), (25, "zip")]:
        preview = tool(i, "verify_workspace", **scope, required_boolean_replay=pins[name])
        evidence(preview, bounded=True)
        stale = dict(pins[name], run_id=subjects[name]["run_id"])
        tool(i+2, "verify_workspace", True, **scope, required_boolean_replay=stale)
        same(stored(i+4, wid), preview)
    commit = tool(31, "commit_workspace", **scope)
    final = stored(33, wid)
    evidence(final)
    same(commit["cache_stats"], final["cache_stats"])
    state = tool(35, "inspect_workspace", workspace_id=wid)
    same([state["workspace_id"], state["state"]], [wid, "committed"])
    version = cfg["positive"][0]["version"]
    snapshot = published["package"]["snapshot_id"]
    same(published["package"]["selection"]["version"], version)
    same(Path(commit["package_path"]).parts[-3:], ["packages", "stdlib", version])
    for boundary in (state, commit):
        same([boundary["revision"], boundary["version"], boundary["snapshot_id"]], [1, version, snapshot])

    other, ids = edit(38, snapshot, "negative")
    same([other == wid, ids["miss"] == pins["first"]["implementation_hash"]], [False, False])
    changed_scope = dict(workspace_id=other, expected_revision=1)
    bad = tool(42, "verify_workspace", **changed_scope)
    same([bad["workspace_id"], bad["revision"], bad["report"]["ok"]], [other, 1, False])
    miss = only(bad["report"]["report"]["sequence_checks"], kind="body_conformance", implementation_hash=ids["miss"])
    new_key = key(subjects["first"], cfg["negative_wire"])
    same(new_key == pins["first"]["query_digest"], False)
    same([miss["history_query_digest"], miss["status"], miss["solver_check"], miss["reason"],
          "checked_certificate" in miss, "verification_run_reuse" in miss],
         [new_key, "UNKNOWN", True, "a verification condition has a countermodel", False, False])
    tool(45, "verify_workspace", True, **changed_scope, required_boolean_replay=pins["first"])
    same(stored(47, other), bad)
    for i, subject, answer in [(17, "first", "unsat"), (18, "zip", "unsat"), (44, None, "sat")]:
        z = events[i]
        same([z.get("subject"), z["solver"], z["exit"], z["stdout"], z["stderr"]],
             [subject, ["/workspace/.llmlang-venv/bin/z3", "-in", "-smt2"], 0, answer + "\n", ""])
    same(events[49], dict(status="prerequisite-only", pins=pins))
    same(len(times), 22)
    return dict(application_rpcs=len(times), rpc_ns=sum(times), max_rpc_ns=max(times),
                snapshot=snapshot, changed_digest=new_key, pins=pins, status=final["report"]["report"]["status"])


def main():
    raw = gzip.decompress((DATA / "raw.jsonl.gz").read_bytes())
    same(sha(raw), "a8d65ea228af4fa0dea14166e5f20d84972b2812dcefe8fd1638475ab316a523")
    for line in (DATA / "SHA256SUMS").read_text().splitlines():
        expected, path = line.split()
        same(sha(raw if path == "raw.jsonl" else (DATA / path).read_bytes()), expected)
    same((DATA / "status").read_text(), "0\n")
    same((DATA / "stderr").read_text(), "")
    manifest = (HERE / "manifest.json").read_bytes()
    same(sha(manifest), "0afe2aeaaec2a28f3777ec3924ba5999332752d1bf43fbf3cc8f1b7ae387eb65")
    subjects = read((HERE.parent / "BOOL-WIRE-REFINEMENT-01/service.json").read_bytes())["subjects"]
    result = audit([read(line) for line in raw.splitlines()], read(manifest), subjects)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
