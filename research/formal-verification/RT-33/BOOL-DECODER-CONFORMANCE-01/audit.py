#!/usr/bin/env python3
"""Check the raw process observations against the frozen independent roster."""
import json, sys
p, obs = (json.load(open(f)) for f in sys.argv[1:])
def proof(value):
    if value is None: return "NA"
    if value.startswith("zeros:"): return ",".join(["0"]*int(value.split(":")[1]))
    return value
assert obs["source_blob"]==p["source_blob"] and obs["source_commit"]==p["source_commit"]
expected={(o,c["id"]):c for o in ("0","3") for c in p["roster"]}
out={}
for r in obs["runs"]:
    key=r["opt"],r["id"]
    c=expected.pop(key)
    assert r["proof"]==proof(c["proof"])
    a,b,got=r["stdout"].split()
    assert (a,b,got)==(str(int(c["parse"])),str(int(c["check"])),proof(c["issue"])), (key,r["stdout"])
    if c["fixture"].startswith(("bounded:","padded:")):
        kind,size=c["fixture"].split(":")
        actual=r["wire"].count("(declare-const ") if kind=="bounded" else len(r["wire"].encode("ascii"))
        assert actual==int(size)
    out[r["id"]]=out.get(r["id"],0)+1
assert not expected
print(json.dumps({"checks_per_profile":len(p["roster"]),"observations":sum(out.values()),"cases":out},indent=2))
