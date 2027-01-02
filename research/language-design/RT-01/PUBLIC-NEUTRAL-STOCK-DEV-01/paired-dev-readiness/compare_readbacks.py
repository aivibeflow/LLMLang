"""Compare only the two exact dev readback cohorts; no tool/model dependencies."""
from hashlib import sha256
import json
from pathlib import Path
import sys

DEV=("balance-release-success-marker","balance-release-refusal-marker")
MARK=b"\nExact graph inventory (read-only):\n"
STOP=b"<|im_end|>\n<|im_start|>assistant\n"

def h(b):return sha256(b).hexdigest()
def verify(a,b,out):
    u,v=[json.loads((x/"prompt-readiness-summary.json").read_bytes()) for x in (a,b)]
    assert [tuple(r["release_order"]) for r in (u,v)]==[DEV,DEV]
    for x in (u,v):
        assert x["heldout_operations"]==x["model_forward_calls"]==0 and x["model_loaded"] is False
    keys=set(u)-{"release_readbacks","runtime_file_digests"}
    assert set(u)==set(v) and all(u[k]==v[k] for k in keys)
    assert {k for k,hsh in u["runtime_file_digests"].items() if v["runtime_file_digests"][k]!=hsh}=={"live.py","audit_live.py"}
    diff=["# Development-only byte comparison","",
          "The readable diff below projects the single changed JSON field instead of repeating the full task prompts.",
          "The focused stream equals the expanded stream with exactly the graph-inventory segment removed, for each release before and after the amendment."]
    receipts=[]
    for name,old,new in zip(DEV,u["release_readbacks"],v["release_readbacks"],strict=True):
        assert old["release_id"]==new["release_id"]==name and old["order"]==new["order"]
        assert all(new[k]==old[k] for k in old if k not in ("expanded_label_package_value","expanded_package_label_matches","prompts","only_expanded_graph_inventory_sha256"))
        x,y=(p/f"{name}.focused.prompt.txt" for p in (a,b))
        assert x.read_bytes()==y.read_bytes()
        views=[]
        for p,r in ((a,old),(b,new)):
            focus=(p/f"{name}.focused.prompt.txt").read_bytes()
            expand=(p/f"{name}.expanded.prompt.txt").read_bytes()
            for label,value in (("focused",focus),("expanded",expand)):
                assert r["prompts"][label]=={"sha256":h(value),"ascii_bytes":len(value)}
            s,t=expand.split(MARK);j,sep,e=t.partition(STOP)
            assert sep==STOP and s+sep+e==focus and h(j)==r["only_expanded_graph_inventory_sha256"]
            views.append(j)
        j,k=views
        actual="0010-balance-transfer"
        source=(f'"package":"{name}"').encode()
        target=(f'"package":"{actual}"').encode()
        assert j.count(source)==1 and j.replace(source,target)==k
        assert old["expanded_label_package_value"]==name and not old["expanded_package_label_matches"]
        assert new["expanded_label_package_value"]==actual and new["expanded_package_label_matches"]
        diff.extend(["",f"## {name}","", "```diff",f"- {source.decode()}",f"+ {target.decode()}","```","",
                     f"Focused unchanged: `{new['prompts']['focused']['sha256']}`.",
                     f"Expanded before: `{old['prompts']['expanded']['sha256']}`. After: `{new['prompts']['expanded']['sha256']}`."])
        receipts.append({"release_id":name,"order":new["order"],"focused_exactly_unchanged":True,
                         "expanded_changed_only_package_value":True,"only_arm_difference":"appended read-only graph inventory",
                         "before":old["prompts"],"amended":new["prompts"]})
    with (out/"DEV-PROMPT-DIFF.md").open("x") as f:f.write("\n".join(diff)+"\n")
    for fn,val in (("readback-original.json",u),("readback-amended.json",v),("prompt-comparison.json",receipts)):
        with (out/fn).open("x") as f:json.dump(val,f,indent=2,sort_keys=True);f.write("\n")
if __name__=="__main__":verify(*map(Path,sys.argv[1:]))
