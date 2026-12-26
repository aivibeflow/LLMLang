"""Independent context, factual change, exact process and cost receipt joins."""
import codecs, json, sys
from pathlib import Path
from audit_gate import BASE, PROJECTS, verify_native, wire
H=Path(__file__).resolve().parent
CFG=json.loads((H/"model-lock.json").read_text())["runtime"]
MARK="\nExact graph inventory (read-only):\n"
STOP="<|im_end|>\n<|im_start|>assistant\n"

def verify(a):
    name=a["case"]; g=PROJECTS[name]; reply=a["reply"]
    tools,reads=wire(a)
    f,pub=[r["row"] for r in reads]
    original=f["canonical_body"]
    c,r=a["candidate"],a["outcome"]
    assert len(reply["known_ids"])+1<=CFG["cap"]
    assert len(reply["input_ids"])+CFG["cap"]<=CFG["context"]
    assert len(reply["trace"])==len(reply["output_ids"])+int(reply["stop"] is not None)<=CFG["cap"]
    assert reply["forward_positions"]==len(reply["input_ids"])+len(reply["output_ids"])-int(reply["stop"] is None)
    assert pub["name"]==g["package"]+".main"
    assert tools["open_workspace"][0][0]["snapshot_id"]==g["snapshot"]
    assert tools["inspect_spg"][0][1]["revision"]==0
    if c is None:
        assert r["status"]=="invalid-reply" and not tools["apply_change_set"]
    else:
        text=bytes.fromhex(reply["raw_hex"]).decode().strip("\r\n")
        if text.startswith(("```\n","```text\n")):
            assert text.endswith("\n```")
            text=text.split("\n",1)[1].rsplit("\n",1)[0]
        first,*rows=text.splitlines()
        tag,term=first.split(" ",1);assert tag=="BODY"
        if g["package"]=="0002-echo":term=f"b'{term}'"
        mapped={}
        for row in rows:
            tag,key,v=row.split(" ",2)
            assert tag=="CASE" and key not in mapped
            mapped[key]=codecs.escape_decode(v.encode("ascii"))[0].hex()
        assert c=={"source":original.replace(g["body_old"],term), "contract_stdout":mapped}
        e,=tools["apply_change_set"];o=e[0]["operations"]
        assert e[0]["expected_revision"]==0 and e[0]["workspace_id"]==tools["open_workspace"][0][1]["workspace_id"]
        bind,=[x for x in o if x["op"]=="bind"]
        assert bind["expected_implementation"]==f["impl_hash"]
        written=[x["canonical_body"] for x in o if x["op"]=="put_function"]
        if written:assert written==[c["source"]]
        else:assert c["source"]==original
        proposed={**{x["id"]:x["stdout"] for x in BASE[name] if "stdout" in x},**mapped}
        contract=[x for x in o if x["op"]=="put_contract"]
        if contract:
            expected={x["id"]:{**x,**({"stdout":proposed[x["id"]]} if x["id"] in proposed else {})} for x in BASE[name]}
            assert {x["predicate"]["id"]:x["predicate"] for x in contract[0]["rules"]}==expected
        if e[2]:
            assert r["status"]=="apply-refused"
        else:
            v,=tools["verify_workspace"]; com,=tools["commit_workspace"]
            assert v[0]==com[0] and v[0]["run_process_cases"] and v[1]["report"]["ok"]!=com[2]
            assert com[0]["expected_revision"]==e[1]["revision"]==1
            if com[2]:
                assert r["status"]=="verification-refused" and com[1]["code"]=="VerificationFailed"
            else:
                b,=tools["build_package"]
                assert b[0]["snapshot_id"]==com[1]["snapshot_id"]==r["artifact_snapshot_id"]
                try:verify_native(name,False,r["judge"]);native=True
                except AssertionError:native=False
                expected_stdout={**{x["id"]:x["stdout"] for x in BASE[name] if "stdout" in x},**g["expected_after"]}
                verdict=(c["source"]==original.replace(g["body_old"],g["body_new"]) and proposed==expected_stdout)
                assert verdict==r["scope_exact"] and native==r["accepted"]
                assert r["status"]==("accepted" if native and verdict else "independent-refusal")
    return {"status":r["status"],"forwards":reply["forward_positions"],"sampled":len(reply["trace"]),
            "model_ns":reply["wall_ns"],"tool_ns":sum(f["elapsed_ns"] for f in a["frames"]),"judge_ns":r.get("judge_ns",0)}

def main(raw,split):
    rows=[json.loads(line) for line in raw.read_text().splitlines()]
    setup,=[r for r in rows if r["kind"]=="setup"]
    assert setup["split"]==split and setup["inventory"]==CFG["tokenizer"]
    attempts=[x for x in rows if x["kind"]=="attempt"]
    all_replies=[x for x in rows if x["kind"]=="generation"]
    key=lambda t:(t["case"],t["context"],t["attempt"],t["reply"])
    assert list(map(key,attempts))==list(map(key,all_replies))
    order=("focused","expanded") if split=="dev" else ("expanded","focused")
    assert tuple(a["context"] for a in attempts if a["attempt"]==1)==order
    name,=(n for n,p in PROJECTS.items() if p["split"]==split)
    assert all(a["case"]==name for a in attempts)
    first={a["context"]:a for a in attempts if a["attempt"]==1}
    p=first["focused"]["reply"]["prompt"]
    q=first["expanded"]["reply"]["prompt"]
    stem,tail=q.split(MARK,1);chunk,sep,end=tail.partition(STOP)
    assert sep==STOP and p==stem+sep+end
    extra=json.loads(chunk)
    _,rs=wire(first["expanded"])
    assert extra["function"]==rs[0]["row"]["impl_hash"] and extra["public"]==rs[1]["row"]["public_contract_hash"]
    arm={z:[verify(t) for t in attempts if t["context"]==z] for z in order}
    assert all(len(group)==2 or (len(group)==1 and group[0]["status"]=="accepted") for group in arm.values())
    correct={z:any(a["status"]=="accepted" for a in group) for z,group in arm.items()}
    print(json.dumps({"split":split,"public_project":name,"paired_delta":int(correct["expanded"])-int(correct["focused"]),
                      "any_accepted":any(correct.values()),"accepted":correct,"attempts":arm},indent=2,sort_keys=True))
if __name__=="__main__":main(Path(sys.argv[1]),sys.argv[2])
