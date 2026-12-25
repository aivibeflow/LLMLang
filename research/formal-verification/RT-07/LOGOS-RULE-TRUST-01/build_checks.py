"""Recompute coverage against the historical objects and five theorem dependency sets."""
from copy import deepcopy
import gzip
import json

from audit import BINDING, HERE, PRIOR, STANDARD, sha
from families import ARCHIVE, LOGOS

assert __debug__
archive=json.loads(gzip.decompress(ARCHIVE.read_bytes()))
baseline=json.loads(PRIOR.read_bytes())
expected=set(baseline["verdict_native_axioms"])


def check(snapshot):
    inv=snapshot["inventory"]
    assert inv["logos"]==LOGOS and inv["pins"]["mathlib"]=="5ed2965256430c3649e86755f9576b54eca72435"
    modules=set(archive["module_inputs"])
    built=modules.intersection(inv["objects"])
    assert inv["built_origins"]==sorted(built)
    assert set(inv["private"])==built
    for m in built:
        prior=archive["module_inputs"][m]
        assert inv["objects"][m]==prior["olean_sha256"]
        assert inv["private"][m]==prior["private_olean_sha256"]
    rows=snapshot["inspected"]
    seen={row["name"] for row in rows}
    assert len(seen)==len(rows)
    subset={name for name in expected if archive["declarations"][name]["module"] in built}
    assert seen.intersection(expected)==subset
    assert snapshot["missing"]==sorted(expected-seen)
    assert snapshot["additional"]==sorted(seen-expected)
    failed=[]
    for row in rows:
        name=row["name"]
        assert row["module"] in built and name.startswith("_private."+row["module"]+".0.")
        assert row["claim"].startswith("decide") and " ".join(row["claim"].split()).endswith("= true")
        assert {"Eq","Bool","Decidable.decide","Bool.true"}<=set(row["constants"])
        result=row["kernel"]
        if "error" in result:
            failed.append(name)
        else:
            assert set(result["dependencies"])<=STANDARD
    assert failed==snapshot["unresolved"]
    return dict(origins=len(built),matched=len(subset),missing=len(expected-seen),
                additional=sorted(seen-expected),conversion_failed=failed,
                direct_kernel=len(subset-set(failed)),claims=len({r["claim"] for r in rows if r["name"] in expected}),
                rules=len(inv["built_rules"]),objects=len(inv["objects"]))


def semantic(receipt):
    assert receipt["model"] and len(receipt["inputs"])==20
    names=[]
    axioms={}
    for row in receipt["steps"]:
        name=row["name"]
        path=BINDING/(name+".lean")
        if not path.is_file():
            path=BINDING/"upstream-model"/path.name
        assert sha(path.read_bytes())==row["source"]
        assert row["exit"]==0 and not row["stderr"]
        names.append(name)
        for line in row["stdout"].replace("\n "," ").splitlines():
            label,values=line.split(" depends on axioms: ")
            axioms[label.strip("'").split(".")[-1]]=set(values.strip("[]").split(", "))
    assert len(names)==len(set(names))
    assert names[-1] in ("LogosUpstreamProgram","LogosSourceRefutation")
    assert axioms["acceptedAssumptions_upstreamSourcePair"]==STANDARD
    if names[-1]=="LogosSourceRefutation":
        assert axioms["checkedRefutation_noDependence"]==STANDARD
        assert axioms["exists_wellFormed_agreeing_model"]-STANDARD=={"Smtm.native_re_canonical_none._native.native_decide.ax_1_1✝"}
    return len(names)


if __name__=="__main__":
    def load(name):
        return json.loads(gzip.decompress((HERE/(name+".json.gz")).read_bytes()))
    snapshot=load("upstream")
    summary=check(snapshot)
    witness=load("witness-imported")
    summary["witness_checkout"]=check(witness)
    roots=[json.loads(line) for line in (HERE/"witness.jsonl").read_text().splitlines()]
    assert [r["root"].split(".")[-1] for r in roots]==["model_wf_nonvacuous","exists_wellFormed_agreeing_model","acceptedAssumptions_upstreamSourcePair","checkedRefutation_noDependence"]
    for i,root in enumerate(roots):
        assert set(root["axioms"])==STANDARD.union(baseline["witness_native_axioms"] if i<2 else [])
    assert "soundVerdict" in roots[-1]["statement"] or "logos_verdict" in roots[-1]["statement"]
    tuple_proof=json.loads((HERE/"tuple.json").read_bytes())
    typed=json.loads(tuple_proof["stdout"].splitlines()[-1])
    assert typed["name"] in summary["conversion_failed"] and set(typed["checked"])==STANDARD
    for key,kind in (("module","objects"),("private","private")):
        assert tuple_proof[key]==snapshot["inventory"][kind]["Cpc.Proofs.Translation.Datatypes"]
    for edit in [lambda d:d["inspected"].pop(),lambda d:d["inspected"].append(d["inspected"][0]),
                 lambda d:d["inventory"].update(logos="stale"),
                 lambda d:d["inventory"]["private"].update({d["inventory"]["built_origins"][0]:"wrong"}),
                 lambda d:d["inspected"][0].update(module="other"),
                 lambda d:d["inspected"][0].update(kernel={"dependencies":["sorryAx"]})]:
        changed=deepcopy(snapshot)
        edit(changed)
        try:
            check(changed)
        except AssertionError:
            continue
        raise ValueError("modified receipt accepted")
    summary["bridge_steps"] = {name:semantic(load(name)) for name in ("bridge","refutation")}
    print(json.dumps(summary,indent=2,sort_keys=True))
