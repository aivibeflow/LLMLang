"""Independent transcript checker. Run with assertions enabled."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey

if not __debug__:
    raise RuntimeError("assertions required")

NAMES = ["direct", "chain", "other"]
OPS = json.loads(Path(__file__).with_name("operations.json").read_text())


def wire(x):
    return json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def H(x):
    return sha256(wire(x)).hexdigest()


def source(n, row, queries):
    w, d = row["create"], row["apply"]
    assert row["request"] == dict(workspace_id=w["workspace_id"], expected_revision=0,
                                  idempotency_key=n, operations=OPS[n])
    assert w["revision"] == 0 and w["workspace_id"] == d["workspace_id"]
    (v, args, result), (c, scope, publication), (i, addr, spg) = row["events"]
    assert [v, c, i] == ["verify_workspace", "commit_workspace", "inspect_spg"]
    assert args == scope == dict(workspace_id=d["workspace_id"], expected_revision=1)
    assert addr == {"snapshot_id": publication["snapshot_id"]}
    assert result["workspace_id"] == d["workspace_id"]
    assert result["revision"] == publication["revision"] == d["revision"] == 1
    assert spg["name"] == n and not spg["manifest"]["dependencies"]
    r = result["report"]["report"]
    assert result["report"]["ok"] is True and result["failures"] == []
    assert r["scalar_status"] == r["status"] == "VERIFIED" and r["primitive_boundaries"] == []
    q = r["boogie_source_sha256"]
    assert sha256(queries[q].encode()).hexdigest() == q
    t, ids = spg["tables"], d["identities"]
    chain = [ids[k] for k in (["main", "middle", "add"] if n == "chain" else ["main", "add"])]
    contract = ids["contract"]
    binding, = t["bindings"].values()
    assert binding["implHash"] == chain[0] and binding["interfaceHash"] == ids["public"]
    assert t["interfaces"][ids["public"]]["publicContractHash"] == contract
    assert set(t["functions"]) == set(chain) and len(set(chain)) == len(chain)
    expected = {("public_refinement", chain[0], None, contract)}
    for node in chain:
        f = t["functions"][node]
        assert f["implHash"] == node and f["providedContractHash"] == contract
        expected.add(("body_conformance", node, None, None))
    assert t["functions"][chain[-1]]["canonicalBody"] == ("{ return 73; }" if n == "other" else "{ return 31; }")
    for x, y in zip(chain, chain[1:]):
        assert t["functions"][x]["canonicalBody"] == '{ return call("' + y + '", "' + contract + '"); }'
        expected.add(("call_compatibility", x, y, contract))
    runs = {}
    for rid in result["run_ids"]:
        run = t["verification_runs"][rid]
        oid = run["obligationHash"]
        assert oid not in runs and run["status"] == "VERIFIED"
        assert rid == run["runId"] == H(["llmlang-verification-run/v2", oid, "VERIFIED",
                                        run["toolchainDigest"], run["checkedAt"]])
        runs[oid] = rid
    assert runs.keys() == t["verification_obligations"].keys()
    roles = {}
    mapping = dict(kind="kind", callerImplHash="caller_impl_hash", calleeImplHash="callee_impl_hash",
                   callerRequiredContractHash="caller_required_contract_hash",
                   publicContractHash="public_contract_hash", verificationContextHash="verification_context_hash")
    for oid, o in t["verification_obligations"].items():
        body = {mapping[k]: v for k, v in o.items() if k != "obligationHash"}
        assert oid == o["obligationHash"] == H(["llmlang-verification-obligation/v1", body])
        expected.remove((o["kind"], o["callerImplHash"], o.get("calleeImplHash"),
                         o.get("publicContractHash", o.get("callerRequiredContractHash"))))
        if o["kind"] == "call_compatibility" or o["callerImplHash"] in chain[1:]:
            roles[oid] = runs[oid]
    assert not expected
    return H(["llmlang-local-claim/v1", row["events"]]), roles


def audit(raw, sha):
    assert raw["revision"] == sha and list(raw["inputs"]) == NAMES and len(raw["logs"]) == 2
    assert 0 < raw["seconds"] < 600
    A, B, C = keys = raw["issuers"]
    assert A < B < C
    roster = {n: source(n, row, raw["queries"]) for n, row in raw["inputs"].items()}
    x, y, z = [raw["inputs"][n]["apply"]["identities"] for n in NAMES]
    assert x["add"] == y["add"] != z["add"] and x["main"] != y["main"]
    counts = Counter()
    for quorum, log in enumerate(raw["logs"], 1):
        stream = iter(log)
        history = {n: {} for n in NAMES}
        signatures = {}
        for phase in ("missing", "stale", "one", "preview", "early", "withdrawn",
                      "replacement", "objection", "readback"):
            if phase == "withdrawn":
                assert next(stream) == ["revoke", A]
            for n, (claim, roles) in roster.items():
                pair = [B, C] if n == "other" else [A, B]
                issuer = {"stale": A, "one": pair[0], "preview": pair[1],
                          "replacement": C if n != "other" else None,
                          "objection": B if n == "chain" else None}.get(phase)
                if issuer is None:
                    continue
                for oid in sorted(roles):
                    event = next(stream)
                    sig = event[6]
                    ok = phase != "objection"
                    stale = phase == "stale"
                    assert event == ["vote", n, claim, oid, issuer, ok, sig, "invalid" if stale else "stored"]
                    bound = roster["chain" if n == "direct" else "direct"][0] if stale else claim
                    assert not stale or bound != claim
                    Ed25519PublicKey.from_public_bytes(bytes.fromhex(issuer)).verify(
                        bytes.fromhex(sig), wire(["llmlang-premise-vote/v1", bound, oid, ok]))
                    if not stale:
                        signatures[n, oid, issuer, ok] = sig
            for n, (claim, roles) in roster.items():
                unrelated = n == "other"
                pair = [B, C] if unrelated else [A, B]
                active = {"missing": [], "stale": [], "one": pair[:1], "preview": pair,
                          "early": pair, "withdrawn": pair if unrelated else [B]}.get(phase, [B, C])
                veto = n == "chain" and phase in ("objection", "readback")
                grants = {o: [[k, signatures[n, o, k, True]] for k in active] for o in roles}
                objections = [[o, B, signatures[n, o, B, False]] for o in sorted(roles)] if veto else []
                closed = len(active) >= quorum
                allowed = closed and not veto
                write = phase not in ("one", "preview", "readback") and (phase != "early" or n != "chain")
                published = None
                if write and allowed:
                    receipt = dict(claim=claim, keys=keys, quorum=quorum, runs=roles,
                                   consumed={o: v[:quorum] for o, v in grants.items()})
                    published = H(receipt)
                    history[n][published] = receipt
                past = {rid: dict(receipt=r, active=not veto and all(
                    k in active for group in r["consumed"].values() for k, _ in group))
                    for rid, r in history[n].items()}
                assert next(stream) == [phase, n, claim, write, dict(
                    local="server-verified", closed=closed, conflicts=objections, grants=grants,
                    allowed=allowed, published=published, history=past)]
                counts[quorum, phase, closed, allowed, bool(published)] += 1
        assert next(stream, None) is None
    return [list(k) + [v] for k, v in sorted(counts.items())]


if __name__ == "__main__":
    sha, path = sys.argv[1:]
    data = json.loads(Path(path).read_text())
    summary = audit(data, sha)
    for change in (lambda l: l.pop(), lambda l: l.append(l[0]),
                   lambda l: l[0].__setitem__(2, l[1][2]),
                   lambda l: l[0][-1].update(allowed=True),
                   lambda l: l[-1][-1].update(history={}),
                   lambda l: l[3].__setitem__(-1, "stored")):
        altered = deepcopy(data)
        change(altered["logs"][0])
        try:
            audit(altered, sha)
        except (AssertionError, StopIteration):
            continue
        raise RuntimeError("mutation survived")
    print(json.dumps(summary))
