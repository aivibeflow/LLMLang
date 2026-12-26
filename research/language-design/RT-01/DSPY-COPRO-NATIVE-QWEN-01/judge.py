"""Independent finite state and ordered-effect verification for staged quotas."""
import json

def _unique(pairs):
    o=dict(pairs)
    if len(o)!=len(pairs):raise ValueError("duplicate-key")
    return o

def read(raw):
    try:o=json.loads(raw.decode("utf-8"),object_pairs_hook=_unique)
    except ValueError:return None
    if type(o) is not dict or set(o)!={"ticket","select","apply"} or type(o["ticket"]) is not str:return None
    a,b=o["select"],o["apply"]
    if type(a) is not dict or set(a)!={"rev","pool"} or any(type(v) is not str for v in a.values()): return None
    if (type(b) is not dict or set(b)!={"pool","quota","effects"} or type(b["pool"]) is not str
        or type(b["quota"]) is not int or type(b["effects"]) is not list or len(b["effects"])!=2
        or any(type(e) is not str for e in b["effects"])):return None
    return o

def amount(c):
    m=c["goal"]; before=c["before"]
    if m["op"]=="add":return before[m["pool"]]+m["value"]
    if m["op"]=="sub":return before[m["pool"]]-m["value"]
    if m["op"]=="copy":return before[m["value"]]
    if m["op"]=="set":return m["value"]
    raise AssertionError(m)

def reference(c):
    m=c["goal"];return {"ticket":c["ticket"],"select":{"rev":c["current"],"pool":m["pool"]},
       "apply":{"pool":m["pool"],"quota":amount(c),"effects":m["effects"][:]}}

def verdict(raw,c):
    o=read(raw)
    if o is None:return {"accepted":False,"defects":["wire-refusal"],"after":None}
    a,b=o["select"],o["apply"];target=c["goal"]["pool"]; before=c["before"]
    defects=[]
    if o["ticket"]!=c["ticket"]:defects.append("issued-ticket")
    if a["rev"]!=c["current"]:defects.append("stale-binding")
    if a["pool"]!=target:defects.append("stage-one-binding")
    if a["pool"]!=b["pool"]:defects.append("inconsistent-stages")
    if b["pool"]!=target:defects.append("edit-scope")
    after=dict(before)
    if b["pool"] in after:after[b["pool"]]=b["quota"]
    else:defects.append("unknown-pool")
    changed=sorted(k for k,v in after.items() if v!=before[k])
    if changed!=[target]:defects.append("changed-pool-set")
    if after[target]!=amount(c):defects.append("wrong-quota")
    if b["effects"]!=c["goal"]["effects"]:defects.append("effect-order-or-membership")
    return {"accepted":not defects,"defects":defects,"after":after,"changed":changed,"effects":b["effects"]}
