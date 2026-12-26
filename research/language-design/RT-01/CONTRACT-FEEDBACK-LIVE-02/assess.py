"""Recompute outcomes from immutable first answers and independent business rules."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import sys

from oracle import INPUTS, alignment, errors, judge, value
from run import F, P, diagnostic, prompts, reference
from toolchain import body, rules


def verify(task, delay, fields, contract, freeze, proof):
    source = body(fields)
    assert source == freeze["canonicalBody"]
    assert sha256(source.encode()).hexdigest() == freeze["sha256"]
    assert all(proof[k] == freeze[k] for k in ("revision","workspace"))
    discrepancies = set() if contract["test"] == "free" else {
        pair for pair in INPUTS if value(fields,*pair) != value(contract,*pair)}
    if proof["status"] in ("VERIFIED","REJECTED"):
        assert proof["verified"] == (not discrepancies)
    assert all((w["arguments"]["a"],w["arguments"]["q"]) in discrepancies for w in proof["witnesses"])
    return judge(fields,delay,task,proof)


def assess(task, records):
    base = records["baseline"]
    assert base["all_inputs"] == len(INPUTS) and base["unaffected_inputs"] == 21
    prior = reference(task,0)
    assert verify(task,0,prior,prior,base["frozen"],base["proof"]) == "clean"
    assert len(records["controls"]) == 2
    for delay,control in zip((0,2),records["controls"]):
        assert max(control["counts"].values()) < 256
        ref = reference(task,delay)
        for name,expected in [("positive","clean"),("edge","caught")]:
            check = control["checks"][name]
            assert verify(task,delay,check["fields"],ref,check["freeze"],check["proof"]) == expected
    results,groups = {},{}
    for arm in P["arms"]:
        first,last = records[arm+"-first"],records[arm+"-final"]
        assert (first["task"],first["arm"]) == (task,arm)
        maintenance = arm.startswith("F")
        delay = 2 if maintenance else 0
        ref = reference(task,delay)
        contract = first["contract"]
        author,prompt = prompts(task,arm,contract)
        assert prompt == first["prompt"] and first["rules"] == rules(contract)
        if author:
            assert records[arm+"-contract"] == dict(prompt=author,fields=contract,rules=rules(contract))
        else:
            assert contract == ref
        assert bool(first["separate"]) == (arm=="E")
        if maintenance:
            assert first["snapshot"] == base["snapshot"] and first["retained"] == base["retained_content"]
        for key in ("contract","interface","workspace"):
            assert first["freeze"][key] == last["freeze"][key]
        for key in ("calls","selected"):
            assert first[key] == last[key][:len(first[key])]
        tokens = [last]+([first["separate"]] if first["separate"] else [])
        calls = [call for record in tokens for call in record["calls"]]
        assert all(c["cached_positions"]+c["forwards"] == len(c["token_ids"]) <= 256 for c in calls)
        assert all(x["masked"] for rec in tokens for x in rec["selected"])
        proof = last["initial"]["primary"]
        assert diagnostic(arm,proof) == last["feedback"]
        if not last["feedback"]:
            assert first["fields"] == last["fields"] and last["initial"] == last["checks"]
        verdicts = []
        for rec,checks in [(first,last["initial"]),(last,last["checks"])]:
            fields = rec["fields"]
            primary = verify(task,delay,fields,contract,rec["freeze"],checks["primary"])
            blind = verify(task,delay,fields,ref,checks["copy"],checks["reference"]) if author else primary
            verdicts.append([primary,blind])
        before,after = (errors(r["fields"],delay,task) for r in (first,last))
        group = (delay,tuple(sorted(contract.items())))
        groups.setdefault(group,[]).append(arm)
        ns = last["ns"]
        results[arm] = dict(verdicts=verdicts,wrong=[len(before),len(after)],gained=len(before-after),
             lost=len(after-before),contract=alignment(contract,delay,task),feedback=bool(last["feedback"]),
             total_ns=sum(ns.values()),repair_ns=ns["repair"]+ns["recheck"],
             selected=sum(len(rec["selected"]) for rec in tokens),forwards=sum(c["forwards"] for c in calls))
    for a,b in [("B","C"),("F0","F1")]:
        for key in ("prompt","fields","calls","selected","snapshot"):
            assert records[a+"-first"][key] == records[b+"-first"][key]
    assert records["D-contract"] == records["E-contract"]
    panels = {}
    mutations = iter(records["mutations"])
    for group in sorted(groups):
        delay,spec = group
        panel = {}
        for test in (F["tasks"][task][2],"always","never"):
            row = next(mutations)
            assert (row["delay"],row["contract"],row["fields"]) == (delay,dict(spec),dict(delay=str(delay),test=test))
            assert errors(row["fields"],delay,task)
            panel[test] = verify(task,delay,row["fields"],dict(spec),row["freeze"],row["proof"])
        panels["/".join(groups[group])] = panel
    assert next(mutations,None) is None
    trace = records["trace"]
    assert [x["operation"] for x in trace["operations"]] == [x["operation"] for x in trace["ns"]]
    return dict(arms=results,mutations=panels,tool_ns_including_controls=sum(x["ns"] for x in trace["ns"]),
                initial=Counter(r["verdicts"][0][0] for r in results.values()))


def load(path):
    return {p.stem:json.loads(p.read_bytes()) for p in path.glob("*.json")}


if __name__ == "__main__":
    root = Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parent
    print(json.dumps({task:assess(task,load(root/task)) for task in F["tasks"]},indent=2))
