"""Recompute matched provider study acceptance, witness behavior and cost."""
import argparse
from functools import lru_cache
from itertools import product
import json
from pathlib import Path

from oracle import CASE, expected, rebate
from provider import helper,quote,render,var


HERE = Path(__file__).resolve().parent
P = json.loads((HERE/"protocol.json").read_bytes())
ARMS = [tuple(arm) for arm in P["arms"]]


def candidate_helper(case,fields,gross,member=False):
    if not member:
        if case["family"]=="T03":
            threshold,amount = int(fields["threshold"]),int(fields["amount"])
            border = fields["boundary"]
            applies = {">=":gross>=threshold,">":gross>threshold,"<":gross<threshold}[border]
            return amount if applies else 0
        return case["amount"] if gross>=case["threshold"] and fields["nonmember"]=="ordinary" else 0
    amount = case["amount"] if gross>=case["threshold"] else 0
    cap,divisor = int(fields["cap"]),int(fields["divisor"])
    gate = cap*divisor-int(fields["cap boundary"]=="early")
    earn = cap if gross>=gate else (gross+(divisor//2 if fields["rounding"]=="nearest" else 0))//divisor
    return amount+earn if fields["selection"]=="stack" else max(amount,earn)


def witness_value(case,hfields,cfields,arguments):
    member = arguments.get("member",False)
    if "g" in arguments:
        return candidate_helper(case,hfields,arguments["g"],member)
    unit,quantity = arguments["u"],arguments["q"]
    gross = unit*quantity
    value = unit if cfields["bind"]=="unit" else gross
    return gross-candidate_helper(case,hfields,value,member and cfields.get("membership") != "false")


def trial_outcome(case,hfields,cfields,out,route):
    membership = var("member") if case["family"]=="T04" else None
    rule = helper(case,hfields,var("g"),membership)
    assert out["canonicalBody"]["helper"] == render(rule,route)
    if "frozen" not in out:
        assert out["status"]=="edit-refused"
        return 0
    pin = out["frozen"]
    qbody = quote(case,hfields,cfields,pin["helper"],pin["helper_contract"])
    assert out["canonicalBody"]["quote"] == render(qbody,route)
    assert out["canonicalWorkspaceBodies"] == {"rebate":render(rule,"text"),"quote":render(qbody,"text")}
    proof = out["proof"]
    calls = [(row["caller_impl_hash"],row["callee_impl_hash"],row["required_contract_hash"]) for row in proof["calls"]]
    assert out["binding"] == (calls==[(pin["quote"],pin["helper"],pin["helper_contract"])])
    for witness in proof["witnesses"]:
        assert witness["status"]=="confirmed-source"
        arguments = witness["arguments"]
        assert witness_value(case,hfields,cfields,arguments) == witness["observed_outcome"]["value"]
    if out["status"]=="accepted":
        scale = 2 if case["family"]=="T04" else 1
        assert proof["ok"] and out["binding"]
        assert out["helper_native"]["examined"]==40001*scale and out["helper_native"]["mismatches"]==0
        assert out["quote_native"]["examined"]==40020*scale and out["quote_native"]["mismatches"]==0
    if out["status"]=="structure-refused":
        assert proof["ok"] and not out["binding"] and out["quote_native"] is None
    if out["status"]=="verification-refused":
        assert not proof["ok"] and out["quote_native"] is None
    return len(proof["witnesses"])



@lru_cache(maxsize=None)
def behavior(case_id, encoded):
    case, fields = CASE[case_id], json.loads(encoded)
    hfields, cfields = fields["helper"], fields["caller"]
    members = (False,True) if case["family"] == "T04" else (False,)
    helper_wrong = set()
    quote_wrong = set()
    for g, member in product(range(40001), members):
        if candidate_helper(case,hfields,g,member) != rebate(case,g,member):
            helper_wrong.add((g,member))
    for unit,quantity,member in product(range(2001),range(1,21),members):
        gross = unit*quantity
        supplied = unit if cfields["bind"] == "unit" else gross
        member_arg = member and cfields.get("membership") != "false"
        actual = gross-candidate_helper(case,hfields,supplied,member_arg)
        if actual != expected(case,unit,quantity,member):
            quote_wrong.add((unit,quantity,member))
    return helper_wrong,quote_wrong


def summarize(row,timing):
    stages = [row[phase+"_result"] for phase in ("first","final")]
    case = CASE[row["id"]]
    model = row["model"]
    fields = [row["first_fields"],row["retry_fields"] or row["first_fields"]]
    witnesses = [trial_outcome(case,item["helper"],item["caller"],result,row["route"])
                 for item,result in zip(fields,stages,strict=True)]
    repair = row["retry_fields"] is not None
    if repair:
        assert stages[0]["status"]!="accepted"
        assert timing["repair_model"] and timing["repair_tools"]
        if "Source replay" in row["retry_prompt"]:
            assert row["feedback"]=="witness" and witnesses[0]
    else:
        assert stages[0]==stages[1] and stages[0]["status"]=="accepted"
    forwards = 0
    for engine in model.values():
        assert all(call["forwards"]+call["cached_positions"]==len(call["token_ids"])<=256 for call in engine["prefix"])
        forwards += sum(call["forwards"] for call in engine["prefix"])
    model_ns = sum(t for phase in (timing["first_model"],timing["repair_model"] or {}) for t in phase.values())
    costs = timing["first_tools"]+(timing["repair_tools"] or [])
    review_ns = sum(item["ns"] for item in costs if item["tool"]=="independent_native_evaluator")
    tool_ns = sum(item["ns"] for item in costs)-review_ns
    accepted = stages[1]["status"]=="accepted"
    before,after = (behavior(row["id"],json.dumps(item,sort_keys=True)) for item in fields)
    assert not accepted or (not after[0] and not after[1])
    errors = {label:{"initial":len(start),"final":len(end),"recovered":len(start-end),"regressions":len(end-start)}
              for label,start,end in zip(("helper","quote"),before,after,strict=True)}
    return {"initial":stages[0]["status"],"final":stages[1]["status"],"witnesses":witnesses,
            "model_ns":model_ns,"toolchain_ns":tool_ns,"evaluator_ns":review_ns,"native_forwards":forwards,
            "selected_tokens":sum(len(engine["tokens"]) for engine in model.values()),
            "source_feedback":"Source replay" in (row["retry_prompt"] or ""),
            "repair_changed_fields":repair and fields[0]!=fields[1],
            "repair":repair,"bounded_behavior":errors,"seconds_per_accepted":(model_ns+tool_ns+review_ns)/1e9 if accepted else None}


def build_chart(results,path):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt":"pinned-provider-workflow","svg.fonttype":"none"})
    fig,axes = plt.subplots(2,2,figsize=(9,5.8),sharey=True)
    for case,axis in zip(CASE,axes.flat,strict=True):
        roster = ["/".join(arm) for arm in ARMS]
        records = [results[case][arm] for arm in roster]
        model = [row["model_ns"]/1e9 for row in records]
        tool = [row["toolchain_ns"]/1e9 for row in records]
        axis.barh(roster,model,label="Model",color="#135572")
        axis.barh(roster,tool,left=model,label="Toolchain",color="#8a4b1d")
        oracle = [row["evaluator_ns"]/1e9 for row in records]
        axis.barh(roster,oracle,left=[left+right for left,right in zip(model,tool,strict=True)],
                  label="Native evaluator",color="#3f7049")
        axis.set_title(case)
        axis.set_xlabel("Observed wall time (s)")
    axes[0,1].legend()
    fig.tight_layout()
    fig.savefig(path,metadata={"Date":None})
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines())+"\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path)
    parser.add_argument("--chart",type=Path)
    args = parser.parse_args()
    def read(name):
        return json.loads((args.directory/name).read_bytes())
    trials,times = read("evidence.json")["rows"],read("timing.json")["rows"]
    result = {case:{} for case in CASE}
    pairs = {}
    for case in CASE:
        matched = [row for row in trials if row["id"]==case]
        assert {(row["route"],row["feedback"]) for row in matched}==set(ARMS) and len(matched)==4
        assert len({json.dumps(row["plan"],sort_keys=True) for row in matched})==1
        assert len({json.dumps(row["first_fields"],sort_keys=True) for row in matched})==1
        for row,timing in zip(trials,times,strict=True):
            assert all(row[key]==timing[key] for key in ("id","route","feedback"))
            if row["id"]==case:
                result[case][row["route"]+"/"+row["feedback"]] = summarize(row,timing)
        pairs[case] = {route:{"witness_minus_generic":int(result[case][route+"/witness"]["final"]=="accepted")
                              -int(result[case][route+"/generic"]["final"]=="accepted")} for route in ("semantic","text")}
    controls = read("controls.json")
    counts = {"native_successes":0,"native_independent_calls":0,"structure_refusals":0,"proof_refusals":0}
    assert {(row["id"],row["route"]) for row in controls if row["control"]=="reference"}==set(product(CASE,("semantic","text")))
    for row in controls:
        out = row["result"]
        trial_outcome(CASE[row["id"]],row["helper_fields"],row["caller_fields"],out,row["route"])
        if row["control"]=="reference":
            counts["native_successes"] += 1
            counts["native_independent_calls"] += out["quote_native"]["examined"]+out["helper_native"]["examined"]
        elif out["status"]=="structure-refused":
            counts["structure_refusals"] += 1
        elif out["status"]=="verification-refused":
            counts["proof_refusals"] += 1
    if args.chart:
        build_chart(result,args.chart)
    print(json.dumps({"cases":result,"independent_controls":counts,"paired_case_differences":pairs},sort_keys=True,indent=2))


if __name__ == "__main__":
    main()
