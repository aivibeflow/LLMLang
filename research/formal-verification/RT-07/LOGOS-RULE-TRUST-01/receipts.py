"""Independent roster, declaration and historical trust checks. No verdict is synthesized."""
from copy import deepcopy
import gzip
import json
from pathlib import Path

from audit import HERE, PRIOR, STANDARD, sha
from strict import strict


def load(name):
    return json.loads(gzip.decompress((HERE/(name+".json.gz")).read_bytes()))


def check_family(native,kernel,imported):
    module = "Cpc.Proofs.Rules.Bool_not_ite_elim"
    root = "_private."+module+".0.typeof_args_of_prog_bool_not_ite_elim_bool"
    names = {n for n in json.loads(PRIOR.read_bytes())["verdict_native_axioms"] if n.startswith(root+".")}
    assert len(names)==601
    assert native["root"]==kernel["root"]==root
    assert native["statement"]==kernel["statement"] and native["sha256"] != kernel["sha256"]
    assert set(native["assumptions"]) == STANDARD|names and len(native["assumptions"]) == len(names)+3
    assert set(kernel["assumptions"]) == STANDARD and len(kernel["assumptions"])==3 and kernel["native"]==[]
    assert len(imported)==len(native["native"])==len(names)
    assert {r["name"] for r in imported} == names
    constants = ["Eq","Bool","Decidable.decide","Ne","Eo.Term","Eo.__eo_typeof","Eo.Term.Stuck",
                 "Eo.Term.Bool","instDecidableNot","Eo.instDecidableEqTerm","Bool.true"]
    for left,right in zip(sorted(native["native"],key=lambda r:r["name"]),imported,strict=True):
        assert left["name"]==right["name"] and right["module"]==module
        assert left["constants"]==right["constants"]==constants
        assert left["claim"]==right["claim"].replace("Eo.","")=="decide (__eo_typeof Term.Stuck ≠ Term.Bool) = true"
        assert right["kernel"]==dict(dependencies=left["checked"]) and set(left["checked"])==STANDARD
    control = load("project-controls")
    assert set(control)=={"changed","same"} and control["same"]["exit"]==0
    assert control["changed"]["exit"]==1 and "Type mismatch" in control["changed"]["stdout"]
    assert control["same"]["source"].replace("y1 = Term.Bool :=","y1 = Term.Stuck :=")==control["changed"]["source"]


def check_local(local):
    trace = load("trace")
    assert [Path(r["args"][-1]).stem for r in trace["steps"] if "-o" in r["args"]]==local["modules"]
    assert len(set(local["modules"]))==len(local["modules"])==20
    rows = local["declarations"]
    assert len(rows)==len({r["name"] for r in rows})==1224
    assert {r["module"] for r in rows}==set(local["modules"])-{"SourceWireRefutationTests"}
    assert all(r["kind"]=="theorem" and set(r["axioms"])<=STANDARD for r in rows)
    assert sum(not r["axioms"] for r in rows)==775
    for row in map(json.loads,(HERE/"roots.jsonl").read_text().splitlines()):
        found, = [r for r in rows if r["name"]==row["root"]]
        assert set(found["axioms"])==set(row["axioms"])
    controls = local["controls"]
    assert set(controls)=={"Admitted","Allowed","Hidden","Native","Sorry","Unused","Wrapped"}
    for label,r in controls.items():
        assert r["eligible"] is (label=="Allowed")
        decls = r["declarations"]
        if label in ("Admitted","Sorry"):
            assert not decls and r["build"]["exit"]==1 and "uses `sorry`" in r["build"]["output"]
            continue
        assert r["build"]["exit"]==0 and decls
        ax = [d["name"] for d in decls if d["kind"]=="axiom"]
        if label=="Allowed":
            assert not ax and all(not d["axioms"] for d in decls)
        else:
            assert len(ax)==1 and all(d["axioms"]==ax for d in decls)
            assert ("native_decide" in ax[0])==(label in ("Hidden","Native"))


def historical():
    evidence = json.loads(PRIOR.read_bytes())
    rows = []
    for name,stats in evidence["theorems"].items():
        key = "witness_native_axioms" if name=="Smtm.model_wf_nonvacuous" else "verdict_native_axioms"
        axioms = sorted(evidence[key]+list(STANDARD))
        assert len(axioms)==len(set(axioms))==stats["total_axioms"]
        assert sha(("\n".join(axioms)+"\n").encode())==stats["set_sha256"]
        rows.append(dict(name=name,axioms=axioms))
    try:
        strict(rows)
    except ValueError as ex:
        assert str(ex).startswith("unapproved dependencies")
        return str(ex)
    raise ValueError("accepted historical native closure")


if __name__=="__main__":
    assert __debug__
    args = [load(name) for name in ("project-native","project-kernel","imported-projection")]
    local = load("local")
    check_family(*args)
    check_local(local)
    for edit in [lambda a,l:a[2].pop(),lambda a,l:a[2].__setitem__(1,a[2][0]),
                 lambda a,l:a[0].update(root="stale"),lambda a,l:a[1]["assumptions"].append("foreign"),
                 lambda a,l:a[2][0].update(claim="true"),lambda a,l:l["declarations"].pop(),
                 lambda a,l:l["controls"]["Native"].update(eligible=True)]:
        changed, altered = deepcopy((args,local))
        edit(changed,altered)
        try:
            check_family(*changed)
            check_local(altered)
        except AssertionError:
            continue
        raise ValueError("alteration admitted")
    print("601 imported projected equalities, 1224 local declarations, 7 rejection checks")
    print("Archived strict-policy refusal:",historical())
