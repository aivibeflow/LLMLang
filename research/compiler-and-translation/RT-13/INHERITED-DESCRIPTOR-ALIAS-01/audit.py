"""Independent cursor oracle for the frozen topology fixture."""
import copy
import json
import sys
from pathlib import Path

def expected(p, shared):
    data = p["input_ascii"].encode("ascii")
    cursor = {"shared": 0} if shared else {"A": 0, "B": 0}
    live = {"A", "B"}
    out = []
    for op, slot in p["steps"]:
        assert slot in live
        k = "shared" if shared else slot
        n = cursor[k]
        if op == "tell":
            value = n
        elif op == "seek2":
            cursor[k] = value = 2
        elif op == "close":
            value = None
            live.remove(slot)
        elif op == "read":
            d = data[n:n+1]
            cursor[k] = n + len(d)
            value = [len(d), d[0] if d else 255]
        elif op == "pread0":
            value = [1, data[0]]
        else:
            raise AssertionError(op)
        out.append({"op":op,"slot":slot,"code":0,"value":value})
    return out, [cursor["shared"]]*2 if shared else [cursor["A"],cursor["B"]]

def classify(events, p):
    assert [(e["op"],e["slot"]) for e in events] == [tuple(x) for x in p["steps"][:len(events)]]
    failing = [i for i,e in enumerate(events) if e["code"] != 0]
    if failing:
        assert failing == [len(events)-1] and events[-1]["value"] is None
        e = events[-1]
        return f"refused:{e['op']}:{e['slot']}:{e['code']}"
    assert len(events) == len(p["steps"])
    for shared, label in [(True,"shared"),(False,"independent")]:
        if events == expected(p,shared)[0]:
            return label
    return "different"

def main(p, left, right):
    assert left == right, "fresh replays disagree"
    roster=[(x,y) for x in p["profiles"] for y in p["cases"]]
    assert [(r["profile"],r["case"]) for r in left["rows"]] == roster
    summary=[]
    for r in left["rows"]:
        observed=classify(r["events"],p)
        if r["profile"]=="linux-posix":
            shared=r["case"]=="duplicate"
            trace,final=expected(p,shared)
            assert r["events"] == trace and r["host_final"] == final
        summary.append({"profile":r["profile"],"case":r["case"],"classification":observed,"hostFinal":r["host_final"]})
    base=expected(p,True)[0]
    assert classify(base,p)=="shared"
    for op, value in [("tell",0),("read",[1,97])]:
        altered=copy.deepcopy(base)
        next(e for e in altered if e["op"]==op and e["slot"]=="B" and e["value"]!=value)["value"]=value
        assert classify(altered,p)=="different"
    return {"rows":summary,"replays_equal":True,"mutations_rejected":2}

if __name__ == "__main__":
    p,l,r=[json.loads(Path(x).read_text()) for x in sys.argv[1:]]
    print(json.dumps(main(p,l,r),indent=2,sort_keys=True))
