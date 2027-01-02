"""Independently check source, real admission, process and native evidence for all controls."""
from collections import defaultdict
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

H=Path(__file__).resolve().parent
PROJECTS=json.loads((H/"projects.json").read_bytes())
BASE=json.loads((H/"baseline-cases.json").read_bytes())
GATE_ORDER=("baseline","positive","body-only","contract-only")

def h(s): return sha256(s.encode()).hexdigest()
def wire(row):
    tools=defaultdict(list); reads=[]
    for f in row["frames"]:
        assert h(f["request_utf8"])==f["request_sha256"] and h(f["response_utf8"])==f["response_sha256"]
        q=json.loads(f["request_utf8"])
        if f["http"]==202:
            assert q["method"]=="notifications/initialized" and not f["response_utf8"]; continue
        rx=json.loads(f["response_utf8"])
        assert q["id"]==rx["id"] and "result" in rx and f["elapsed_ns"]>0
        y=rx["result"]
        if q["method"]=="tools/call":
            p=q["params"]
            tools[p["name"]].append((p["arguments"],y.get("structuredContent") or json.loads(y["content"][0]["text"]),y.get("isError",False)))
        if q["method"]=="resources/read":
            z=y["contents"][0]
            assert q["params"]["uri"]==z["uri"]
            reads.append(json.loads(z["text"]))
    return tools,reads

def verify_native(case,old,observed):
    frozen=PROJECTS[case]
    expected={z["id"]:z for z in BASE[case]}
    if not old:
        expected={key:{**z,**({"stdout":frozen["expected_after"][key]} if key in frozen["expected_after"] else {})} for key,z in expected.items()}
    for z in frozen["extra"]:
        expected[z["id"]] = {"exit":0,"stderr":"","stdout":z["before" if old else "after"]}
    assert len(observed)==len(expected) and set(expected)=={z["id"] for z in observed}
    for a in observed:
        w=expected[a["id"]]
        assert a["exit"]>=0 and (a["exit"]!=0 if w["exit"]=="nonzero" else a["exit"]==w["exit"])
        assert a["stdout"]==w.get("stdout")
        if "stderr" in w: assert a["stderr"]==w["stderr"]
        assert a["match"]

def inspect_gate(row):
    name,arm,result=row["case"],row["arm"],row["result"]
    want=PROJECTS[name]
    tools,reads=wire(row)
    assert len(tools["import_package"])==5
    imp=tools["import_package"][-1][1]
    assert imp["snapshot_id"]==want["snapshot"]
    ws,=tools["open_workspace"]
    assert ws[0]=={"snapshot_id":want["snapshot"]} and ws[1]["base_snapshot"]==want["snapshot"] and ws[1]["revision"]==0
    assert len(reads)==2
    live_body, public=reads[0]["row"],reads[1]["row"]
    assert live_body["canonical_body"].count(want["body_old"])==1 and public["name"]==want["package"]+".main"
    v,=tools["verify_workspace"]
    assert v[0]["run_process_cases"] and v[1]["report"]["ok"]==result["preview_ok"]
    for case in v[1]["report"]["report"]["process_cases"]:
        assert case["case"]["id"] in {x["id"] for x in BASE[name]}
    assert result["process_cases"]==len(BASE[name])
    old=arm=="baseline"
    matching=arm in ("baseline","positive")
    if not old:
        app,=tools["apply_change_set"]
        assert app[0]["workspace_id"]==ws[1]["workspace_id"] and app[0]["expected_revision"]==0
        assert app[1]["revision"]==v[0]["expected_revision"]==1 and v[0]["workspace_id"]==ws[1]["workspace_id"]
        cmd=app[0]["operations"]
        bind,=[x for x in cmd if x["op"]=="bind"]
        assert bind["expected_implementation"]==live_body["impl_hash"]
        spec=[x for x in cmd if x["op"]=="put_contract"]
        assert bool(spec)==(arm!="body-only")
        if spec:
            by={r["predicate"]["id"]:r["predicate"] for r in spec[0]["rules"]}
            assert set(by)=={r["id"] for r in BASE[name]}
            for baseline in BASE[name]:
                expected={**baseline}
                k=baseline["id"]
                if k in want["expected_after"]:expected["stdout"]=want["expected_after"][k]
                assert by[k]==expected
        candidate=[x for x in cmd if x["op"]=="put_function"]
        if arm!="contract-only":
            assert len(candidate)==1
            before=live_body["canonical_body"]
            actual=candidate[0]["canonical_body"]
            assert actual==before.replace(want["body_old"],want["body_new"],1)
        elif candidate:
            assert candidate[0]["canonical_body"]==live_body["canonical_body"]
        c,=tools["commit_workspace"]
        assert c[0]==v[0] and c[2]!=matching
        if matching:
            assert c[1]["snapshot_id"]==result["candidate_snapshot"]
        else:
            assert c[1]["code"]=="VerificationFailed" and result["catalog_unchanged"]
            failures = {x["evidence"]["case"]["id"] for x in c[1]["verification"]["failures"] if x["kind"]=="process-case"}
            assert failures==set(want["expected_after"])
            assert sorted(result["check_failures"])==sorted(("process-case",case) for case in failures) or sorted(map(tuple,result["check_failures"]))==sorted(("process-case",case) for case in failures)
            assert tools["inspect_spg"][0][1]==tools["inspect_spg"][-1][1]
    else:
        assert not tools["apply_change_set"] and not tools["commit_workspace"]
    assert result["preview_ok"]==matching
    if matching:
        assert result["process_status"]=="PASSED"
        b,=tools["build_package"]
        assert b[0]["snapshot_id"]==result["artifact_snapshot_id"]==(want["snapshot"] if old else result["candidate_snapshot"])
        assert b[0]["target"]=="linux-x86_64" and not b[0]["optimize"]
        verify_native(name,old,result["judge"])
    else:
        assert not tools["build_package"] and "judge" not in result
    return {"passed":True,"process_cases":result["process_cases"],"native_cases":len(result.get("judge",[])),
            "candidate_snapshot":result.get("candidate_snapshot"),"status":result["preview_status"],
            "refused_process_cases":sorted(x[1] for x in result.get("check_failures",[]))}

def main(raw):
    rows=[json.loads(x) for x in raw.read_text().splitlines()]
    assert all(r["kind"]=="gate" for r in rows)
    assert [(r["case"],r["arm"]) for r in rows]==[(n,a) for n in PROJECTS for a in GATE_ORDER]
    results={r["case"]+"/"+r["arm"]:inspect_gate(r) for r in rows}
    incomplete=deepcopy(rows[1]);incomplete["result"]["judge"][0]["stdout"]="bad"
    wrong=deepcopy(rows[-1]);wrong["result"]["catalog_unchanged"]=False
    for x in (incomplete,wrong):
        try:inspect_gate(x)
        except AssertionError:pass
        else:raise AssertionError("accepted malformed gate evidence")
    print(json.dumps({"qualified":True,"controls":results},indent=2,sort_keys=True))

if __name__=="__main__":main(Path(sys.argv[1]))
