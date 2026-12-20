#!/usr/bin/env python3
"""Independent ordered behavior, debug line and exact delivery check."""
import json
import re
import sys

doc=json.load(open(sys.argv[1]))
counts={}
assert len(doc["runs"])==6
assert {(r["repetition"],r["profile"]) for r in doc["runs"]} == {
    (i,k) for i in (0,1) for k in ("split","no_build_id","discard_local")}
for r in doc["runs"]:
    phase={p["phase"]:p for p in r["phases"]}
    assert list(phase)==["prime_v1","warm_v1","edit_v2","warm_v2","fresh_v2"]
    checks={}
    inline_checks={}
    for tag,x in phase.items():
        change=10 if tag.endswith("v1") else 20
        expected="".join(f"{i+change} {i+3} {i+5}\n" for i in (-11,0,29))
        rt=x.get("runtime",{})
        assert rt.get("exit")==0 and rt.get("stdout")==expected,(r["profile"],tag)
        old=x["old_api"]
        if change==10:
            assert old["exit"]==0 and x["old_api_run"]["stdout"]=="17\n"
        else:
            assert old["exit"]!=0 and "E0425" in old["stderr"]
        hit=re.search(r"(?m)^.*consumer\.rs:(\d+)",x.get("line",{}).get("stdout",""))
        checks[tag]=bool(hit and 5<=int(hit[1])<=7)
        frames=x.get("inline_line",{}).get("stdout","").splitlines()[1::2]
        leaf=bool(frames and re.search(r"/bridge\.rs:1(?:\s|$)",frames[0]))
        outer=[re.search(r"/consumer\.rs:(\d+)",line) for line in frames[1:]]
        inline_checks[tag]=leaf and any(m and 5<=int(m[1])<=7 for m in outer)
    w,c=phase["edit_v2"],phase["fresh_v2"]
    assert phase["prime_v1"]["archive"] != w["archive"] == c["archive"]
    artifact=w["artifact"]==c["artifact"]
    companion="companion" in w and w["companion"]==c.get("companion")
    old,edited=phase["warm_v1"]["work_products"],w["work_products"]
    reused=sorted(k for k in old.keys() & edited.keys() if old[k]==edited[k])
    changed_sections=sorted(k for k in w["sections"].keys() | c["sections"].keys()
                            if w["sections"].get(k)!=c["sections"].get(k))
    counts[(r["repetition"],r["profile"])]={"exe_exact":artifact,"dwp_exact":companion,
       "marker_lines":checks,"inline_marker_lines":inline_checks,"physical_reuse":len(reused),
       "old_products":len(old),"edited_products":len(edited),
       "old_replaced_or_removed":len(old)-len(reused),"changed_sections":changed_sections,
       "elapsed_edit_ns":next(x["elapsed_ns"] for x in w["commands"] if x["args"][-1]=="consumer"),
       "elapsed_fresh_ns":next(x["elapsed_ns"] for x in c["commands"] if x["args"][-1]=="consumer")}
print(json.dumps({f"{i}:{k}":v for (i,k),v in sorted(counts.items())},sort_keys=True,indent=2))
