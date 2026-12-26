"""Recompute outcomes from ordinary RPC receipts and separately frozen literal rows."""
from collections import defaultdict
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from statistics import mean
import sys

HERE = Path(__file__).resolve().parent
CASES = json.loads((HERE/"cases.json").read_bytes())
CFG = json.loads((HERE/"protocol.json").read_bytes())

def hash_bytes(s):
    return sha256(s.encode()).hexdigest()

def payload(result):
    return result.get("structuredContent") or json.loads(result["content"][0]["text"])

def verify_wire(row):
    rpc = defaultdict(list)
    for fr in row["frames"]:
        req = json.loads(fr["request_utf8"])
        assert hash_bytes(fr["request_utf8"]) == fr["request_sha256"]
        assert hash_bytes(fr["response_utf8"]) == fr["response_published_sha256"]
        assert fr["response_projected"] == (fr["response_original_sha256"] != fr["response_published_sha256"])
        assert not fr["response_projected"] or "/disposable-study" in fr["response_utf8"]
        assert fr["elapsed_ns"] > 0
        if fr["http"] == 202:
            assert req["method"] == "notifications/initialized" and not fr["response_utf8"]
            continue
        res = json.loads(fr["response_utf8"])
        assert req["id"] == res["id"] and "result" in res
        if req["method"] == "resources/read":
            ind = res["result"]["contents"][0]
            assert req["params"]["uri"] == ind["uri"]
            rpc["read"].append((req["params"],json.loads(ind["text"])["row"]["canonical_body"],False))
        elif req["method"] == "tools/call":
            p = req["params"]
            rpc[p["name"]].append((p["arguments"],payload(res["result"]),res["result"].get("isError",False)))
    boot, = rpc["create_package"]
    first, second, *other = rpc["apply_change_set"] if len(rpc["apply_change_set"]) >= 2 else [rpc["apply_change_set"][0], None]
    ws = boot[1]["workspace_id"]
    assert first[0]["workspace_id"] == ws and first[0]["expected_revision"] == boot[1]["revision"]
    assert not first[2] and boot[1]["revision"] + 1 == first[1]["revision"]
    ids = first[1]["identities"]
    inc = ids["incumbent"]
    old = [o["canonical_body"] for o in first[0]["operations"] if o.get("id") == "incumbent"][0]
    for params, source, bad in rpc["read"]:
        assert params["uri"] == boot[1]["resource_uri"] + "/object/functions/" + inc and source == old and not bad
    new_rev = first[1]["revision"]
    current = inc
    observed_edit = []
    for req, res, refused in [x for x in (second,*other) if x is not None]:
        assert req["workspace_id"] == ws and req["expected_revision"] == new_rev
        bindings = [o for o in req["operations"] if o["op"] == "bind"]
        assert bindings == [{"op":"bind","interface":ids["api"],"implementation":{"local":"candidate"},
                             "expected_implementation":current}]
        actual, = [o["canonical_body"] for o in req["operations"] if o["op"] == "put_function"]
        observed_edit.append(actual)
        if not refused:
            assert res["revision"] == new_rev + 1
            new_rev, current = res["revision"], res["identities"]["candidate"]
    wanted_edits = [i["canonicalBody"] for i in row["turns"] if i["action"] == "EDIT"]
    assert observed_edit == (wanted_edits if "body" not in row else [row["body"]])
    published = []
    for v, c in zip(rpc["verify_workspace"],rpc["commit_workspace"],strict=True):
        assert v[0] == c[0] and v[0]["workspace_id"] == ws
        assert v[1]["report"]["ok"] == (not c[2])
        if c[2]:
            assert c[1]["code"] == "VerificationFailed"
            if row["arm"] == "boundary":
                witnesses = [w for check in v[1]["report"]["report"].get("checks",[])
                             for w in check.get("body_counterexamples",[]) if w["status"] == "confirmed-source"]
                assert witnesses
        else:
            published.append(c[1]["snapshot_id"])
    for build, sid in zip(rpc["build_package"], published, strict=True):
        assert build[0]["snapshot_id"] == sid
        assert build[0]["artifact_kind"] == "c_shared" and not build[0]["optimize"] and not build[2]
    assert len(published) <= 1
    terminal = row["terminal"]
    if published:
        assert wanted_edits or row["arm"] in {"positive","baseline"}
        assert terminal["snapshot"] == published[0]
        f = CASES[row["case"]]
        fee = f["from" if row["arm"] == "baseline" else "to"]
        should = [x + (fee if x in f["charged"] else 0) for x in range(21)]
        got = terminal["native"]
        assert got["x"] == list(range(21)) and got["expected"] == should and len(got["observed"]) == 21
        errors = [i for i in range(21) if should[i] != got["observed"][i]]
        assert got["mismatches"] == errors
        assert terminal["status"] == ("accepted" if not errors else "native-refusal")
    else:
        assert terminal["status"] not in {"accepted","native-refusal"}
    actual_reads = len(rpc["read"])
    expected_reads = (row["arm"] == "automatic") + sum(i["action"] == "READ" for i in row["turns"])
    assert actual_reads == expected_reads
    for index, turn in enumerate(row["turns"]):
        rep = turn["reply"]
        first_message = rep["prompt"].split("<|im_start|>assistant\n", 1)[0]
        assert (old in first_message) == (row["arm"] == "automatic")
        assert len(rep["output_ids"]) + int(rep["stop"] is not None) <= CFG["runtime"]["cap"]
        assert len(rep["input_ids"]) + CFG["runtime"]["cap"] <= CFG["runtime"]["context"]
        assert rep["forward_positions"] == len(rep["input_ids"]) + len(rep["output_ids"]) - int(rep["stop"] is None)
        assert len(rep["trace"]) == len(rep["output_ids"]) + int(rep["stop"] is not None)
        assert len(rep["known_ids"]) + 1 <= CFG["runtime"]["cap"]
        assert index + 1 == turn["turn"] and 0 < rep["prefill_ns"] <= rep["wall_ns"] and rep["decode_ns"] >= 0
    return {"tool_ns":sum(frame["elapsed_ns"] for frame in row["frames"]),
            "model_ns":sum(t["reply"]["wall_ns"] for t in row["turns"]),
            "forward_positions":sum(t["reply"]["forward_positions"] for t in row["turns"]),
            "sampled_positions":sum(len(t["reply"]["trace"]) for t in row["turns"]),
            "judge_ns":terminal.get("judge_ns",0), "actions":[i["action"] for i in row["turns"]],
            "status":terminal["status"]}

def analyze(path, phase):
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    starts = [r for r in rows if r["kind"] == "model-setup"]
    assert len(starts) == 1 and starts[0]["phase"] == phase
    rows_final = [r for r in rows if r["kind"] == "final"]
    key = lambda r: (r["case"],r["arm"])
    roster = [k for k,v in CASES.items() if v["split"] == phase]
    expected = [(k,a) for idx,k in enumerate(roster) for a in
                ("baseline","positive","boundary",*(("automatic","on-request") if idx % 2 == 0 else ("on-request","automatic")))]
    assert [key(r) for r in rows_final] == expected
    raw_replies = [r for r in rows if r["kind"] == "generation"]
    assert [(key(g),g["turn"],g["reply"]) for g in raw_replies] == [(key(r),t["turn"],t["reply"]) for r in rows_final for t in r["turns"]]
    prefix = {key(r): verify_wire(r) for r in rows_final}
    live = defaultdict(dict)
    for k in roster:
        assert [prefix[k,a]["status"] for a in ("baseline","positive","boundary")] == ["accepted","accepted","verification-refused"]
        for a in ("automatic","on-request"):
            live[k][a] = prefix[k,a]
    deltas = [int(live[k]["automatic"]["status"]=="accepted") - int(live[k]["on-request"]["status"]=="accepted") for k in roster]
    costs = {}
    for arm in ("automatic","on-request"):
        rs = [live[k][arm] for k in roster]
        n = sum(r["status"]=="accepted" for r in rs)
        values = {key:sum(r[key] for r in rs) for key in ("model_ns","tool_ns","judge_ns","forward_positions","sampled_positions")}
        all_ns = sum(values[k] for k in ("model_ns","tool_ns","judge_ns"))
        costs[arm] = {**values,"accepted":n,"total_ns_per_accepted":all_ns/n if n else None}
    # Verify oracle sensitivity using a changed observation with all inputs kept intact.
    positive = next(r for r in rows_final if r["arm"] == "positive")
    falsified = deepcopy(positive)
    falsified["terminal"]["native"]["observed"][0] += 1
    for altered in (falsified, {**positive,"frames":positive["frames"][:-1]}):
        try:
            verify_wire(altered)
        except (AssertionError, ValueError):
            pass
        else:
            raise AssertionError("accepted an altered archived result")
    scenario = [mean(cell) for cell in product(deltas,repeat=len(deltas))]
    return {"phase":phase,"live":live,"arm_costs":costs,"paired_deltas":deltas,
            "empirical_full_resample_range":[min(scenario),max(scenario)],"paired_mean":mean(deltas),
            "n_matched_cases":len(roster),"accepted_positive_controls":len(roster),"dev_gate":any(v["accepted"] for v in costs.values()),
            "model_setup":starts[0]}

if __name__ == "__main__":
    print(json.dumps(analyze(Path(sys.argv[1]),sys.argv[2]),sort_keys=True,indent=2))
