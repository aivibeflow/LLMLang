"""Independent oracle for the live MCP and owner-operation transcript."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

if not __debug__:
    raise RuntimeError("assertions required")

FIX = json.loads(Path(__file__).with_name("cases.json").read_text())
ORDER = ["single", "dependent", "control", "objected", "stale", "pending"]


def wire(x):
    return json.dumps(x, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def H(x):
    return sha256(wire(x)).hexdigest()


def pin(x):
    assert re.fullmatch("[0-9a-f]{64}", x)
    return x


def source(n, draft, subject, version):
    program = subject["source"]
    assert program["name"] == n and program["manifest"]["dependencies"] == {}
    assert program["selection"] == {"entry_point": None, "version": version}
    tables = program["tables"]
    assert "verification_runs" not in tables
    ids = draft["identities"]
    nodes = [ids[k] for k in (["main", "middle", "add"] if n in ("dependent", "pending")
                              else ["main", "add"])]
    contract = ids["contract"]
    value = FIX["packages"][n][2]["canonical_body"][0][1][1]
    rule, = tables["contract_rules"].values()
    assert rule["contract_hash"] == contract and rule["predicate"] == f"result == {value}"
    assert rule["kind"] == "ensures"
    binding, = tables["bindings"].values()
    assert binding["impl_hash"] == nodes[0] and binding["interface_hash"] == ids["public"]
    public = tables["interfaces"][ids["public"]]
    assert public["name"] == n + ".value" and public["public_contract_hash"] == contract
    assert set(nodes) == set(tables["functions"]) and len(nodes) == len(set(nodes))
    expected = {("public_refinement", nodes[0], None, contract)}
    for j, node in enumerate(nodes):
        row = tables["functions"][node]
        assert row["impl_hash"] == node and row["provided_contract_hash"] == contract
        expected.add(("body_conformance", node, None, None))
        if j + 1 < len(nodes):
            to = nodes[j + 1]
            expected.add(("call_compatibility", node, to, contract))
            assert row["canonical_body"] == '{ return call("' + to + '", "' + contract + '"); }'
        else:
            assert row["canonical_body"] == "{ return " + str(value) + "; }"
    roles = {}
    for oid, row in tables["verification_obligations"].items():
        body = dict(row)
        assert body.pop("obligation_hash") == oid == H(["llmlang-verification-obligation/v1", body])
        kind, caller = row["kind"], row["caller_impl_hash"]
        expected.remove((kind, caller, row.get("callee_impl_hash"),
                         row.get("caller_required_contract_hash", row.get("public_contract_hash"))))
        if kind == "call_compatibility" or caller != nodes[0]:
            roles[oid] = caller == nodes[-1] and n in ("single", "dependent", "pending")
    assert not expected and sorted(roles) == subject["roles"]
    return roles


def check_trial(t, threshold, cold, queries):
    policy = t["policy"]
    a, b, c = policy["keys"]
    assert a < b < c and policy["quorum"] == threshold and t["restart"] is cold
    pin(policy["instance"])
    it = iter(t["events"])
    history, votes, published, outcomes = {}, [], {}, []

    def call(name, args, error=False):
        event = next(it)
        assert event[:3] == [name, args, error] and len(event) == 4
        return event[3]

    def pid(phase):
        label, value = next(it)
        assert label == phase + "-pid" and type(value) is int and value > 0
        return value

    def catalog():
        assert call("inspect_spg", {}) == {"packages": [
            dict(name=k, snapshot_id=published[k], version="1.0.0") for k in sorted(published)]}

    def build(name, active):
        snapshot = published[name]
        result = call("build_package", dict(snapshot_id=snapshot, target="linux-x86_64"), not active)
        if active:
            assert result["verification_status"] == "unchecked" and result["snapshot_id"] == snapshot
            assert name + ".value" in result["exports"]
            kind, digest = next(it)
            assert kind == "artifact"
            pin(digest)
        else:
            assert result["code"] == "AdmissionDenied" and "artifact" not in result
        outcomes.append(("build", name, active))

    def vote(key, role, yes):
        item = next(it)
        assert item[:5] == ["vote", claim, role, key, yes] and len(item) == 6
        signature = item[5]
        Ed25519PublicKey.from_public_bytes(bytes.fromhex(key)).verify(
            bytes.fromhex(signature), wire(["llmlang-issuer-vote/v1", claim, role, yes]))
        votes.append([claim, role, key, int(yes), signature])
        return signature

    for n in ORDER:
        before = pid("preview")
        w = call("create_package", dict(name=n, language_version="0.1.0.0.0"))
        wid = w["workspace_id"]
        assert w["revision"] == 0
        d = call("apply_change_set", dict(workspace_id=wid, expected_revision=0,
                                          idempotency_key=n, operations=FIX["packages"][n]))
        assert d["workspace_id"] == wid and d["revision"] == 1
        history[n] = d["identities"]
        scope = dict(workspace_id=wid, expected_revision=1)
        v = call("verify_workspace", scope)
        subject = v["issuer_admission"]["subject"]
        roles = source(n, d, subject, "1.0.0")
        claim = H(subject)
        grants = {role: [] for role in roles}
        vetoes = []

        def check(v, sub, approvals, closed, allowed):
            assert v["report"]["ok"] is True and v["failures"] == []
            report = v["report"]["report"]
            assert report["status"] == report["scalar_status"] == "VERIFIED"
            q = report["boogie_source_sha256"]
            assert sha256(queries[q].encode()).hexdigest() == q == sub["query"]
            assert sub["domain"] == "llmlang-issuer-admission/v1" and sub["policy"] == H(policy)
            assert v["workspace_id"] == sub["workspace"] == wid
            assert v["revision"] == sub["revision"] == scope["expected_revision"]
            pin(sub["toolchain"])
            assert v["issuer_admission"] == dict(subject=sub, claim=H(sub), grants=approvals,
                                                  vetoes=vetoes, closed=closed, allowed=allowed)

        check(v, subject, grants, False, False)
        for role in sorted(roles):
            for issuer in (a if roles[role] else b, c):
                grants[role].append([issuer, vote(issuer, role, True)])
        if n == "objected":
            first = min(roles)
            vetoes.append([first, b, vote(b, first, False)])
        check(call("verify_workspace", scope), subject, grants, True, n != "objected")
        if n == "stale":
            edited = call("apply_change_set", dict(**scope, idempotency_key="edit", operations=FIX["edit"]))
            assert edited["workspace_id"] == wid and edited["revision"] == 2
            scope["expected_revision"] = 2
        if n == "pending":
            assert next(it) == ["revoke", a]
            grants = {k: [x for x in items if x[0] != a] for k, items in grants.items()}
        current = pid("commit")
        assert (current != before) == cold
        closed = n != "stale" and (n != "pending" or threshold == 1)
        allowed = closed and n != "objected"
        result = call("commit_workspace", scope, not allowed)
        outcomes.append(("commit", n, allowed))
        if allowed:
            sid = published[n] = pin(result["snapshot_id"])
            assert result["package_path"].endswith("/packages/" + n + "/1.0.0")
            tag, uri, verified = next(it)
            assert tag == "resource" and uri == f"llmlang://workspace/{wid}/verification/1"
            assert result["issuer_admission"] == verified["issuer_admission"]
            spg = call("inspect_spg", dict(snapshot_id=sid))
            assert spg["name"] == n and spg["version"] == "1.0.0"
            stored = spg["tables"]
            expected = set(subject["source"]["tables"]["verification_obligations"])
            assert set(stored["verification_obligations"]) == expected
            for rid in verified["run_ids"]:
                row = stored["verification_runs"][rid]
                assert row["status"] == "VERIFIED" and row["toolchainDigest"] == subject["toolchain"]
                assert rid == row["runId"] == H(["llmlang-verification-run/v2", row["obligationHash"],
                    "VERIFIED", row["toolchainDigest"], row["checkedAt"]])
                expected.remove(row["obligationHash"])
            assert not expected
            build(n, True)
        else:
            assert result["code"] == "AdmissionDenied" and "snapshot_id" not in result
            verified = result["verification"]
            if n == "stale":
                subject = verified["issuer_admission"]["subject"]
                assert H(subject) != claim
                grants = {k: [] for k in source(n, d, subject, "1.1.0")}
        check(verified, subject, grants, closed, allowed)
        gen = verified["cache_stats"]["generation"]
        if n != "stale":
            assert gen["misses"] > 0 if cold else gen["hits"] > 0 and gen["misses"] == 0
        catalog()
        assert next(it) == ["packages", sorted(f"packages/{key}/1.0.0/package.json" for key in published)]
    assert history["single"]["add"] == history["dependent"]["add"] == history["pending"]["add"]
    assert history["single"]["add"] != history["control"]["add"]
    assert history["single"]["main"] == history["dependent"]["middle"]
    assert t["votes"] == votes and t["revoked"] == [[a]]
    for restart in (False, True):
        observed = pid("readback")
        assert (observed != current) == restart
        for n in ("single", "dependent", "control"):
            build(n, n == "control" or threshold == 1)
        catalog()
    assert next(it, None) is None
    return outcomes


def audit(data, sha):
    assert data["revision"] == sha and len(data["trials"]) == 4 and 0 < data["seconds"] < 3600
    counts = Counter()
    for j, t in enumerate(data["trials"]):
        q = 1 + j // 2
        observed = check_trial(t, q, bool(j % 2), data["queries"])
        if j % 2:
            assert observed == prior
        prior = observed
        counts.update((q, phase, outcome) for phase, _, outcome in observed)
    return [list(k) + [counts[k]] for k in sorted(counts)]


if __name__ == "__main__":
    sha, path = sys.argv[1:]
    raw = json.loads(Path(path).read_bytes())
    result = audit(raw, sha)
    for edit in (lambda e: e.pop(), lambda e: e.insert(0, e[0]),
                 lambda e: e[3][-1]["issuer_admission"].update(allowed=True),
                 lambda e: e[3][-1]["issuer_admission"]["subject"].update(revision=9),
                 lambda e: e[4].__setitem__(2, e[6][2]),
                 lambda e: e[4].__setitem__(1, "0" * 64),
                 lambda e: next(x for x in e if x[0] == "revoke").__setitem__(1, "0" * 64)):
        changed = deepcopy(raw)
        edit(changed["trials"][0]["events"])
        try:
            audit(changed, sha)
        except (AssertionError, StopIteration):
            continue
        raise RuntimeError("mutation survived")
    print(json.dumps(result))
