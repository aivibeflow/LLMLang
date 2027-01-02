"""Recompute stock-feedback outcomes, paired boundaries and mutation scores."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from oracle import INPUTS, body_observations, body_value, compare_edits, contract_observations, detection, expected
from toolchain import body, rules


HERE = Path(__file__).resolve().parent
F = json.loads((HERE/"fixtures.json").read_bytes())


def verify_proof(proof,fields):
    for witness in proof["witnesses"]:
        a,q = (int(witness["arguments"][name]) for name in ("a","q"))
        seen = int(witness["observed_outcome"]["value"])
        assert witness["status"] == "confirmed-source" and (a,q) in INPUTS
        assert body_value(fields,a,q) == seen


def verify_arm(row):
    floor = row["floor"]
    assert rules(row["contract_fields"],floor) == row["contract_rules"]
    assert contract_observations(row["contract_fields"],floor) == row["contract_observations"]
    for phase in ("first","final"):
        fields,freeze = row[phase],row[phase+"_freeze"]
        canonical = body(fields)
        assert canonical == freeze["canonicalBody"] and sha256(canonical.encode()).hexdigest() == freeze["sha256"]
        assert body_observations(fields,floor) == row[phase+"_oracle"]
        verify_proof(row[phase+"_proof"],fields)
        verify_proof(row[phase+"_reference"],fields)
    assert row["first_freeze"]["contract"] == row["final_freeze"]["contract"]
    assert row["first_freeze"]["interface"] == row["final_freeze"]["interface"]
    assert compare_edits(row["first"],row["final"],floor) == row["delta"]
    start = detection(row["first"],floor,row["first_proof"]["status"],row["first_proof"]["witnesses"])
    assert start == row["first_class"]
    if row["feedback"] is None:
        assert row["first"] == row["final"]
    else:
        assert row["arm"] in ("C","D","E","F1") and row["first_proof"]["witnesses"]
        example = row["first_proof"]["witnesses"][0]
        a,q = (example["arguments"][name] for name in ("a","q"))
        got = example["observed_outcome"]["value"]
        assert row["feedback"] == f"\nVerifier rejects. Source replay a={a}, q={q}, output={got}. Revise fields.\n"
    assert (row["contract_prompt"] is not None) == (row["arm"] in ("D","E"))
    groups = [row["model"]] + ([row["separate_author"]] if row["separate_author"] else [])
    for group in groups:
        assert all(call["forwards"]+call["cached_positions"]==len(call["token_ids"])<=256 for call in group["calls"])
    return groups


def contract_key(floor,contract):
    return str(floor)+"/"+"/".join(value for _name,value in sorted(contract.items()))


def classify_mutations(rows):
    summary = {}
    for item in rows:
        floor,fields = item["floor"],item["fields"]
        key = contract_key(floor,item["contract"])
        assert item["freeze"]["canonicalBody"] == body(fields)
        verify_proof(item["proof"],fields)
        actual = body_observations(fields,floor)
        assert actual == item["oracle"] and actual["mismatches"] > 0
        observed = detection(fields,floor,item["proof"]["status"],item["proof"]["witnesses"])
        assert item["classification"] == observed
        summary.setdefault(key,{})[item["id"]] = observed
    assert len(rows) == 3*len(summary)
    counts = {key:dict(Counter(value.values())) for key,value in summary.items()}
    return {"by_contract":summary,"counts":counts,"oracle_killed":len(F["mutations"])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path)
    parser.add_argument("--chart",type=Path)
    args = parser.parse_args()
    def read(name):
        return json.loads((args.directory/name).read_bytes())
    evidence, clock = read("evidence.json"),read("timing.json")
    rows = {row["arm"]:row for row in evidence["rows"]}
    clock = {row["arm"]:row for row in clock["rows"]}
    assert len(rows) == len(evidence["rows"]) == 7 and set(rows) == set(clock) == {"A","B","C","D","E","F0","F1"}
    assert "Contract:" not in rows["A"]["body_prompt"]
    assert rows["B"]["body_prompt"] == rows["C"]["body_prompt"] and rows["B"]["first"] == rows["C"]["first"]
    assert rows["F0"]["body_prompt"] == rows["F1"]["body_prompt"] and rows["F0"]["first"] == rows["F1"]["first"]
    baseline = evidence["baseline"]
    assert baseline["all_inputs"] == 420 and baseline["unaffected_inputs"] == 21
    for arm in ("F0","F1"):
        assert rows[arm]["start_snapshot"] == baseline["snapshot"] and rows[arm]["retained"] == baseline["retained_content"]
    assert rows["D"]["contract_fields"] == rows["E"]["contract_fields"]
    assert rows["E"]["separate_author"] and rows["D"]["separate_author"] is None
    phases = {}
    for arm,row in rows.items():
        contexts = verify_arm(row)
        first,final = (row[phase+"_oracle"]["mismatches"] for phase in ("first","final"))
        acceptable = final == 0 and row["final_reference"]["verified"] and row["contract_observations"]["aligned"]
        model_ns = sum(clock[arm][phase] for phase in ("author_ns","first_model_ns","repair_model_ns"))
        tool_ns = sum(clock[arm][phase] for phase in ("first_tool_ns","first_secondary_tool_ns","repair_tool_ns"))
        # Independent causal behavior classification is at the one projected operation level.
        branch = {"success":0,"shortage":0}
        for a,q in INPUTS:
            if body_value(row["first"],a,q) != expected(a,q,row["floor"]):
                branch["success" if a-q>=row["floor"] else "shortage"] += 1
        phases[arm] = {"first_mismatch_branches":branch,"first_mismatches":first,"final_mismatches":final,
                       "initial_class":row["first_class"],"reported_feedback":row["feedback"] is not None,
                       "authored_reference_verdicts":[row["first_proof"]["status"],row["first_reference"]["status"]],
                       "contract_observations":row["contract_observations"],"delta":row["delta"],"accepted":acceptable,
                       "selected_tokens":sum(len(context["selected_tokens"]) for context in contexts),
                       "native_forwards":sum(call["forwards"] for context in contexts for call in context["calls"]),
                       "model_ns":model_ns,"tool_ns":tool_ns,"repair_model_ns":clock[arm]["repair_model_ns"],
                       "repair_tool_ns":clock[arm]["repair_tool_ns"],
                       "seconds_per_independent_acceptance":(model_ns+tool_ns)/1e9 if acceptable else None}
    mutations = classify_mutations(evidence["mutations"])
    mutations["by_arm"] = {arm:contract_key(row["floor"],row["contract_fields"]) for arm,row in rows.items()}
    assert set(mutations["by_arm"].values()) == set(mutations["by_contract"])
    result = {"arms":phases,"mutations":mutations}
    if args.chart:
        draw(phases,args.chart)
    print(json.dumps(result,sort_keys=True,indent=2))


def draw(phases,path):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt":"live-stock-feedback", "svg.fonttype":"none"})
    fig, axes = plt.subplots(1,2,figsize=(8.6,3.5))
    arms = list(phases)
    axes[0].plot([row["first_mismatches"] for row in phases.values()],arms,"o",label="First",color="#165273")
    axes[0].plot([row["final_mismatches"] for row in phases.values()],arms,"x",label="Final",color="#88471f")
    initial = [row["model_ns"]/1e9 for row in phases.values()]
    axes[1].barh(arms,initial,label="Model",color="#165273")
    axes[1].barh(arms,[row["tool_ns"]/1e9 for row in phases.values()],left=initial,label="Toolchain",color="#88471f")
    for ax in axes:
        ax.invert_yaxis()
        ax.legend()
    axes[0].set_xlabel("Mismatched inputs (out of 420)")
    axes[1].set_xlabel("Observed arm wall time (s)")
    fig.tight_layout()
    fig.savefig(path,metadata={"Date":None})
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines())+"\n")


if __name__ == "__main__":
    main()
