"""Independent role scoring against frozen public rules and exact local source."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
P = json.loads((HERE / "protocol.json").read_bytes())
DESIGN = json.loads((HERE / "presentations.json").read_bytes())
KEY = json.loads((HERE / "oracle.json").read_bytes())


def pinned(path):
    def git(*args):
        return subprocess.check_output(["git","-C",str(ROOT),*args])
    blob = git("rev-parse",f"{P['baseline']}:{path}").decode().strip()
    assert blob == P["pins"][path]
    return git("cat-file","blob",blob)


def load_project(name):
    file = f"agent-test-tasks/examples/projects/{name}.py"
    raw = pinned(file)
    namespace = {}
    exec(compile(raw,file,"exec"),namespace)
    return namespace, sha256(raw).hexdigest(), raw.decode()


def pricing_control(actual):
    def permitted(gross, member):
        store = 100 if gross >= 1000 else 0
        loyalty = min(gross//12,250) if member else 0
        best = max(store,loyalty)
        options = {label for label,money in (("Store",store),("Member",loyalty)) if money == best}
        return best, options if best else {"None"}
    rebate, quote = actual["rebate"],actual["quote"]
    direct, quoted = 0, 0
    for g, member in product(range(40001),(False,True)):
        amount, allowed = permitted(g,member)
        observed_amount, observed_label = rebate(g,member)
        assert observed_amount == amount and observed_label in allowed
        assert (min(g,3000)//12 if member else 0) == (min(g//12,250) if member else 0)
        direct += 1
    for unit,count,member in product(range(2001),range(1,21),(False,True)):
        gross = unit*count
        amount, allowed = permitted(gross,member)
        net, observed_label = quote(unit,count,member)
        assert net == gross-amount and observed_label in allowed
        quoted += 1
    assert permitted(1200,True) == (100,{"Store","Member"})
    assert permitted(120,True) == (10,{"Member"})
    assert permitted(0,True) == (0,{"None"})
    assert 39999 not in {unit*count for unit,count in product(range(2001),range(1,21))}
    return {"direct":direct,"quote":quoted,"tie":{"gross":1200,"member":True},"body":"conforms"}


def lowering_control(actual):
    def interpret(program,initial):
        registers = initial
        trace = []
        for command,arg in program:
            if command == "emit":
                trace.append((arg,registers))
            else:
                total = registers + arg
                if total not in range(-128,128):
                    return "Overflow",None,tuple(trace)
                registers = total
        return "Ok",registers,tuple(trace)
    alphabet = tuple(("add",value) for value in (-128,-1,0,1,127)) + (("emit",0),("emit",1))
    programs, observations, changed = 0, 0, 0
    for length in range(4):
        for program in product(alphabet,repeat=length):
            lowered = actual["lower"](program)
            assert len(lowered) <= len(program) and all(command != "add" or arg != 0 for command,arg in lowered)
            programs += 1
            for initial in range(-128,128):
                expected, offered = interpret(program,initial),interpret(lowered,initial)
                assert expected == actual["run"](program,initial) and offered == actual["run"](lowered,initial)
                observations += 1
                changed += expected != offered
    with_trace = (("emit",1),("add",1),("add",-1))
    lowered = actual["lower"](with_trace)
    failed, offered = interpret(with_trace,127),interpret(lowered,127)
    assert failed == ("Overflow",None,((1,127),)) and offered == ("Ok",127,((1,127),))
    trace = (("emit",0),("emit",1))
    first, reverse = interpret(trace,4),interpret(trace[::-1],4)
    assert first[:2] == reverse[:2] and sorted(first[2]) == sorted(reverse[2]) and first[2] != reverse[2]
    unfused = (("add",1),("add",2))
    assert actual["lower"](unfused) != unfused
    assert interpret((("add",-128),),0) == ("Ok",-128,())
    return {"programs":programs,"observations":observations,"changed":changed,"body":"violates",
            "failure_prefix_control":{"original":with_trace,"offered":lowered,"initial":127,
                                      "original_observation":failed,"offered_observation":offered},
            "trace_permutation_control":{"original":first,"reordered":reverse,"initial":4},
            "legal_unfused_output":unfused,"domain_inclusion_control":(("add",-128),)}


def fingerprint(digests):
    encoded = json.dumps(digests,sort_keys=True,separators=(",",":")).encode("ascii")
    return sha256(encoded).hexdigest()


def task_scores(entry, sources):
    role,task,project = (entry[key] for key in ("role","task","project"))
    setup, checked = entry["prepare"],entry["check"]
    output = "contract.md" if role == "author" else "audit.md"
    digest,raw_source = sources[project]
    assert digest == entry["source_sha256"]
    assert setup["task_id"] == checked["task_id"] == task and setup["output"] == checked["output"] == output
    base = {"brief.md":entry["brief_sha256"],project+".py":digest}
    assert fingerprint(base) == setup["baseline_sha256"] == checked["baseline_sha256"]
    assert fingerprint(base | {output:sha256(entry["document"].encode()).hexdigest()}) == checked["candidate_sha256"]
    answers = {row["id"]:row["answer"] for row in entry["rows"]}
    expected = KEY[role][task]
    assert set(answers) == {*expected,"body"}
    archived_file = next(path for path in P["pins"] if f"/examples/{task}-" in path)
    source_brief = pinned(archived_file).decode()
    facts = dict(re.findall(r"^- ([PCR][1-5])\. ([^\n]+)$",source_brief,re.M))
    windows = {question["id"]:question for question in DESIGN[role][task]}
    selected, forwarded, prefix_max = 0,0,0
    for row in entry["rows"]:
        assert f"- {row['id']}: {json.dumps(row['answer'],sort_keys=True)}\n" in entry["document"]
        fields = row["fields"]
        assert set(fields) == set(row["answer"]) and all(answer in fields[key] for key,answer in row["answer"].items())
        if row["id"] == "body":
            item = DESIGN["body"][project]
            lo,hi = item["source"]
            assert "\n".join(raw_source.splitlines()[lo-1:hi]) in row["prompt"]
            assert all(facts[key] in row["prompt"] for key in item["rules"])
        else:
            expect = windows[row["id"]]
            assert facts[expect["rule"]] in row["prompt"]
            if role == "auditor":
                assert facts[row["id"]] in row["prompt"]
            else:
                assert all(not key.startswith("C") for key in facts)
        assert "oracle.json" not in row["prompt"] and "Counterexample" not in row["prompt"]
        selected += len(row["tokens"])
        forwarded += sum(call["forwards"] for call in row["calls"])
        assert row["calls"] and all(call["forwards"]+call["cached_positions"] == len(call["token_ids"])
                                   for call in row["calls"])
        assert row["prefix_budget"] <= 250
        prefix_max = max(prefix_max,max(len(call["token_ids"]) for call in row["calls"]))
    assert prefix_max <= P["max_context"]
    body = answers["body"]
    result = {"body_answer":body,"body_joint_correct":body == KEY["body"][project],
              "body_verdict_correct":body["public verdict"] == KEY["body"][project]["public verdict"],
              "faulty_body_correct":body["faulty body"] == KEY["body"][project]["faulty body"],
              "selected_tokens":selected,"native_forwards":forwarded,"peak_prefix":prefix_max}
    if role == "author":
        fields = {rule:{field:answers[rule][field] == value for field,value in goals.items()}
                  for rule,goals in expected.items()}
        result["author"] = {"full_rules":sum(all(check.values()) for check in fields.values()),"rules":len(fields),
                            "fields_correct":sum(sum(grade.values()) for grade in fields.values()),
                            "fields":sum(len(grade) for grade in fields.values()),"observed":fields,
                            "uncertain_fields":sum(value == "unsure" for key in expected for value in answers[key].values())}
    else:
        counts = Counter({key:0 for key in ("correct_clean","false_alarms","clean_abstentions","detected_defects",
                                             "correct_defect_type","missed_defects","defect_abstentions")})
        for clause,kind in expected.items():
            actual = answers[clause]["disposition"]
            finding = actual in ("too weak","too strict")
            if kind == "aligned":
                counts["false_alarms" if finding else "clean_abstentions" if actual == "unsure" else "correct_clean"] += 1
            else:
                counts["detected_defects" if finding else "missed_defects"] += 1
                counts["correct_defect_type"] += actual == kind
                counts["defect_abstentions"] += actual == "unsure"
        result["auditor"] = {"clauses":len(expected),"clean":sum(val=="aligned" for val in expected.values()),
                             "defective":sum(val!="aligned" for val in expected.values()),**counts,
                             "observed":{clause:answers[clause]["disposition"] for clause in expected}}
    return result


def draw(scores,path):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt":"pinned-contract-role", "svg.fonttype":"none"})
    fig,axes = plt.subplots(1,2,figsize=(8,3.2))
    for panel, items, keys, labels, colors in (
        (axes[0],("T56","T60"),("fields_correct","fields"),("Matched fields","All fields"),("#175d80","#dadfe3")),
        (axes[1],("T57","T61"),("detected_defects","defective"),("Detected defects","Defects present"),("#834a1f","#dadfe3")),
    ):
        roles = [scores[task].get("author") or scores[task]["auditor"] for task in items]
        for item,label,color in zip(reversed(keys),reversed(labels),reversed(colors),strict=True):
            panel.barh(items,[role[item] for role in roles],color=color,label=label)
        panel.legend()
        panel.set_xlabel("Count of preregistered fields or clauses")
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
    pricing, pricing_hash, pricing_raw = load_project("pricing")
    lowering, lowering_hash, lowering_raw = load_project("lowering")
    sources = {"pricing":(pricing_hash,pricing_raw),"lowering":(lowering_hash,lowering_raw)}
    controls = {"pricing":pricing_control(pricing),"lowering":lowering_control(lowering)}
    assert controls["pricing"]["body"] == KEY["body"]["pricing"]["public verdict"]
    assert controls["lowering"]["body"] == KEY["body"]["lowering"]["public verdict"]
    archive = read("evidence.json")
    assert set(row["task"] for row in archive["rows"]) == {"T56","T57","T60","T61"}
    scores = {row["task"]:task_scores(row,sources) for row in archive["rows"]}
    by_kind = {}
    for evidence_seed in P["seeds"]:
        clocks = read(f"timing-{evidence_seed}.json")
        assert clocks["seed"] == evidence_seed
        by_kind[str(evidence_seed)] = {row["task"]:{
            "wall_ns":sum(clock["wall_ns"] for clock in row["questions"].values()),
            "cpu_ns":sum(clock["cpu_ns"] for clock in row["questions"].values()),
            "native_forward_ns":sum(clock["forward_ns"] for clock in row["questions"].values())} for row in clocks["rows"]}
    result = {"roles":scores,"controls":controls,"timing":by_kind}
    if args.chart:
        draw(scores,args.chart)
    print(json.dumps(result,sort_keys=True,indent=2))


if __name__ == "__main__":
    main()
