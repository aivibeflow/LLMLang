"""Exact finite graph check, with no model, schema compiler or matcher imports."""
import json
from copy import deepcopy

def _unique(pairs):
    data=dict(pairs)
    if len(data)!=len(pairs): raise ValueError("duplicate-key")
    return data

def read_reply(raw):
    try: o=json.loads(raw.decode("utf-8"),object_pairs_hook=_unique)
    except ValueError: return None
    if type(o) is not dict or set(o)!={"job","selection","update"} or type(o["job"]) is not str: return None
    a,b=o["selection"],o["update"]
    if type(a) is not dict or set(a)!={"edge","current"} or any(type(x) is not str for x in a.values()): return None
    if (type(b) is not dict or set(b)!={"edge","endpoint","events"}
        or any(type(b[k]) is not str for k in ("edge","endpoint"))
        or type(b["events"]) is not list or len(b["events"])!=2
        or any(type(e) is not str for e in b["events"])): return None
    return o

def verdict(raw,case):
    o=read_reply(raw)
    if o is None: return {"ok":False,"defects":["reader-refusal"],"after":None,"events":None}
    old=case["before"]; a,b=o["selection"],o["update"]; target=case["expected"]["edge"]
    errors=[]
    if o["job"]!=case["job"]: errors.append("issued-scope")
    if a["edge"]!=target or a["current"]!=old.get(target): errors.append("wrong-stage-binding")
    if b["edge"]!=a["edge"]: errors.append("incoherent-stages")
    if b["edge"]!=target: errors.append("wrong-edit-scope")
    after=deepcopy(old)
    if b["edge"] in old: after[b["edge"]]=b["endpoint"]
    else: errors.append("unknown-edge")
    changed=sorted(e for e in old if old[e]!=after[e])
    if changed!=[target]: errors.append("changed-edge-set")
    if after[target]!=case["expected"]["endpoint"]: errors.append("wrong-endpoint")
    if b["events"]!=case["expected"]["events"]: errors.append("effect-order-or-membership")
    return {"ok":not errors,"defects":errors,"changed":changed,"after":after,"events":b["events"]}

def reference(case):
    e=case["expected"]
    return {"job":case["job"],"selection":{"edge":e["edge"],"current":case["before"][e["edge"]]},
            "update":{"edge":e["edge"],"endpoint":e["endpoint"],"events":e["events"]}}
