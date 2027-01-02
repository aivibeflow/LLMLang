"""Independent finite-state oracle; no parsers, native runtime or producer imports."""
from copy import deepcopy

def assess(obj,case):
    if obj is None:
        return {"accepted":False,"violations":["parse-refusal"],"snapshots":[]}
    if obj["ticket"]!=case["id"] or len(obj["stages"])!=2:
        return {"accepted":False,"violations":["issued-ticket-or-stage-count"],"snapshots":[]}
    oracle=case["oracle"]
    state={area:{"binding":binding,"phase":"stable"} for area,binding in oracle["before"].items()}
    all_errors=[]; records=[]
    # Reference acceptance derives from an independently specified initial graph and target commitments,
    # not expected serialized stages. Commit and installation are distinct transitions.
    for i,entry in enumerate(obj["stages"]):
        errors=[]
        area=entry["scope"]
        effects=entry["effects"]
        if area!=oracle["target"]: errors.append("scope")
        if entry["binding"]!=oracle["selected"]: errors.append("binding")
        expected=oracle["ordered_traces"][i]
        if effects!=expected:
            errors.append("effect-order" if sorted(effects)==sorted(expected) else "effect-membership")
        before=deepcopy(state)
        if area in state:
            state[area]={"binding":entry["binding"],"phase":("reserved","live")[i]}
        if i and before[oracle["target"]]["phase"]!="reserved":
            errors.append("missing-reservation")
        changed=sorted(key for key in state if state[key]!=before[key])
        if changed!=[oracle["target"]]: errors.append("changeset-scope")
        records.append({"before":before,"after":deepcopy(state),"changed":changed,"observed_effects":effects})
        all_errors.extend(f"stage{i+1}:{err}" for err in errors)
    return {"accepted":not all_errors,"violations":all_errors,"snapshots":records}

def reference(case):
    o=case["oracle"]
    return {"ticket":case["id"],"stages":[
        {"binding":o["selected"],"scope":o["target"],"effects":e[:]} for e in o["ordered_traces"]]}

def diagnostics(before,after):
    if before is None or after is None:
        return None
    return {"binding_changed":[s["binding"] for s in before["stages"]]!=[s["binding"] for s in after["stages"]],
            "scope_changed":[s["scope"] for s in before["stages"]]!=[s["scope"] for s in after["stages"]],
            "effects_changed":[s["effects"] for s in before["stages"]]!=[s["effects"] for s in after["stages"]],
            "ticket_changed":before["ticket"]!=after["ticket"]}
