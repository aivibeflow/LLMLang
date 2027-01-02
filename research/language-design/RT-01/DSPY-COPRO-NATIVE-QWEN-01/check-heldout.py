"""Independently derive final quotas for the four new held-out arithmetic families from fixture metadata."""
import json
from pathlib import Path
from collections import Counter
from functools import reduce
from operator import add
file=Path(__file__).with_name("evaluation.json")
cases=json.loads(file.read_bytes())
assert len(cases)==len({c["ticket"] for c in cases})==8 and set(Counter(c["family"] for c in cases).values())=={2}
for c in cases:
    b=c["before"]; m=c["goal"]; d=c["derivation"]; k=d["kind"]; old=b[m["pool"]]
    if k=="sum": want=sum(b[p] for p in d["pools"])
    elif k=="cap":want=min(old+d["add"],d["ceiling"])
    elif k=="sequential":want=reduce(add,d["deltas"],old)
    elif k=="branch":want=d["yes"] if b[d["check"]]<d["lt"] else d["no"]
    else:raise AssertionError(d)
    assert want==m["value"] and want!=old and m["op"]=="set"
print("Verified eight independently derived held-out target amounts in four distinct arithmetic families.")
