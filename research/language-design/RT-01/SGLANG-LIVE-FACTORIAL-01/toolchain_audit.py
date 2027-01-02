"""Audit the exact accepted plans associated with ordinary staged Toolchain requests."""
from hashlib import sha256
import json
from pathlib import Path
import sys

import oracle


def stable(record):
    return sha256(json.dumps(record, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def hash_text(text):
    return sha256(text.encode()).hexdigest()


def call(entry, method, expected_id, error=False):
    req, rsp = (entry[name] for name in ("request", "response"))
    assert hash_text(req) == entry["request_sha256"] and hash_text(rsp) == entry["response_published_sha256"]
    if method == "commit_workspace":
        assert entry["projection"] == "temporary package_path prefix only"
        assert entry["response_original_sha256"] != entry["response_published_sha256"]
    else:
        assert entry["response_original_sha256"] == entry["response_published_sha256"]
    q, a = json.loads(req), json.loads(rsp)
    assert q["id"] == a["id"] == expected_id and q["jsonrpc"] == a["jsonrpc"] == "2.0"
    assert q["method"] == "tools/call" and q["params"]["name"] == method
    envelope = a["result"]
    assert envelope.get("isError", False) is error
    result = envelope.get("structuredContent")
    return q["params"]["arguments"], result if result is not None else json.loads(envelope["content"][0]["text"])


def decode(code):
    a, rem = divmod(code, 1000)
    b, rem2 = divmod(rem, 100)
    order = "RL" if rem2 >= 50 else "LR"
    delta = rem2 - (50 if order == "RL" else 0) - 20
    return {"binding":{1:"A", 2:"P"}[a], "call":{0:"selected", 1:"P", 2:"A"}[b],
            "order":order, "delta":delta}


def checked(raw, wire):
    observed = {}
    assert set(wire) == {c["id"] for c in oracle.ROSTER["heldout"]}
    for c in oracle.ROSTER["heldout"]:
        cid = c["id"]
        winner = next(((i, r) for i, r in enumerate(raw["records"][cid]["independent/schema"]["rows"])
                       if oracle.check(cid, r["reply"]) == "accepted"), None)
        trace = wire[cid]
        if winner is None:
            assert trace == {"not_submitted": "no accepted registered slot"}
            observed[cid] = {"not_submitted": True}
            continue
        slot, row = winner
        assert trace["slot"] == slot and trace["attempt_sha256"] == stable(row)
        expected = oracle.parse(row["reply"])["stages"]
        frames = trace["frames"]
        assert len(frames) == 12 and json.loads(frames[0]["request"])["method"] == "initialize"
        assert json.loads(frames[1]["request"])["method"] == "notifications/initialized"
        create, out0 = call(frames[2], "create_package", 2)
        assert create["name"] == "sglang-live-" + cid and out0["revision"] == 0
        w = out0["workspace_id"]
        seed, prep = call(frames[3], "apply_change_set", 3)
        ids = prep["identities"]
        assert seed["workspace_id"] == w and seed["expected_revision"] == 0 and prep["revision"] == 1
        q0, before = call(frames[4], "inspect_workspace", 4)
        stale, err = call(frames[5], "apply_change_set", 5, error=True)
        q1, unchanged = call(frames[6], "inspect_workspace", 6)
        assert q0 == q1 == {"workspace_id":w} and before == unchanged and before["revision"] == 1
        assert stale["expected_revision"] == 0 and err["code"] == "StaleRevision"
        prior = ids["initial"]
        stages = []
        for idx in range(2):
            applied, out = call(frames[7 + idx*2], "apply_change_set", 7 + idx*2)
            insp, after = call(frames[8 + idx*2], "inspect_workspace", 8 + idx*2)
            assert applied["workspace_id"] == w and applied["expected_revision"] == idx + 1
            assert out["workspace_id"] == w and out["revision"] == after["revision"] == idx + 2
            put, bind = applied["operations"]
            assert put["op"] == "put_function" and put["provided_contract"] == ids["spec"]
            name = f"stage{idx + 1}"
            assert put["id"] == name and put["canonical_body"].startswith("{ return ")
            code = int(put["canonical_body"].removeprefix("{ return ").removesuffix("; }"))
            assert decode(code) == expected[idx]
            assert bind == {"op":"bind","interface":ids["export"],"implementation":{"local":name},
                            "expected_implementation":prior}
            active, = after["exports"]
            assert active["interface_hash"] == ids["export"] and active["impl_hash"] == out["identities"][name]
            assert insp == {"workspace_id":w}
            if idx == 0:
                assert stale["operations"] == applied["operations"] and stale["workspace_id"] == w
            stages.append(after["revision"])
            prior = active["impl_hash"]
        scope, publication = call(frames[-1], "commit_workspace", 11)
        assert scope == {"workspace_id":w, "expected_revision":3} and publication["snapshot_id"]
        observed[cid] = {"stale_unchanged_r1":True, "observed_applied_revisions":stages,
                         "committed":True, "snapshot":publication["snapshot_id"],
                         "total_with_setup_ns":trace["total_with_setup_ns"]}
    return observed


if __name__ == "__main__":
    assert len(sys.argv) == 3
    args = [json.loads(Path(x).read_bytes()) for x in sys.argv[1:]]
    print(json.dumps(checked(*args), sort_keys=True, indent=2))
