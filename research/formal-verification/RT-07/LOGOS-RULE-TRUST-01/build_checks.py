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
        assert " ".join(row["claim"].split()).startswith(("decide ","(decide ")) and " ".join(row["claim"].split()).endswith("= true")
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


def conditional(results,review):
    assert results["full"]["exit"]==1
    assert "Unknown identifier `term_type_has_no_none_components_of_non_none`" in results["full"]["log"]
    original,alternate = (results[name]["report"] for name in ("native","kernel"))
    assert original["statement"]==alternate["statement"] and "type_has_no_none_components" in original["statement"]
    assert set(alternate["assumptions"])<=STANDARD and not alternate["native"]
    prefix="_private.Cpc.Proofs.Closed.IsClosedRec.0.smtx_typeof_uop_eo_list_cons_apply_eq_none."
    archived={n for n in expected if n.startswith(prefix)}
    names=set(original["assumptions"])-STANDARD
    assert len(names)==len(archived)==len(review["imported"])==167
    assert names=={r["name"] for r in review["imported"]}
    assert review["archive"]==dict(matched=sorted(names&archived),extra=sorted(names-archived),missing=sorted(archived-names))
    for row in review["imported"]:
        assert row["claim"].replace("SmtEval.","")=="decide (native_zleq 0 (native_zneg 1) = false) = true"
        assert row["kernel"]==dict(dependencies=[])
    assert review["controls"]["same"]["exit"]==0
    assert review["controls"]["altered"]["exit"]==1 and "Type mismatch" in review["controls"]["altered"]["stdout"]
    return {k:len(v) for k,v in review["archive"].items()}


def resource_checks(receipt):
    files=receipt["files"]
    for record in files.values():
        assert sha(record["text"].encode())==record["sha256"]
    def read(key):
        return files[key]["text"]
    statuses={name[:-5]:int(read(name)) for name in files if name.endswith(".exit")}
    assert statuses["rules"]==statuses["cache"]==143
    assert statuses["resume"]==124 and statuses["post/available"]==3
    assert statuses["post/read"]==1 and statuses["post/targets"]==124
    assert read("post/read.log").strip().endswith("before auditing: Cpc.ApiCorrect")
    assert "Cpc.Proofs.TypePreservation.Nonvacuity" in json.loads(read("post/read/before.json"))["objects"]
    assert statuses["compose"]==1 and read("compose.log").strip().endswith("before auditing: Cpc.ApiCorrect")
    for label in ["prepare","proof-hygiene","proof-modularity","parser","runtime","witness","extension","refutation"]:
        assert statuses[label]==0
    assert "response 403" in read("cache.log")
    assert "Rule count: 614" in read("resume.log") and "Rule batch 2/" not in read("resume.log")
    assert "Local 4.34 checks matched" in read("gate.log")
    assert "native_decide" not in read("extension.log")
    assert "exists_wellFormed_agreeing_model" in read("extension.log")
    assert "Build completed successfully (983 jobs)." in read("witness.log")
    assert "Cpc.ApiCorrect" not in json.loads(read("post/read/before.json"))["objects"]
    assert read("start.mem")==read("resume.mem")==read("post/targets.mem")
    after=json.loads(read("post/after-rules.json"))
    secs={label:int(read(label+".end"))-int(read(label+".start"))
          for label in ("gate","witness","extension","compose","resume","post/available","post/targets")}
    secs["interrupted"]=int(read("end"))-int(read("start"))
    return dict(exits=statuses,seconds=secs,limits=receipt["limits"],after_rules=dict(
        origins=len(after["built_origins"]),objects=len(after["objects"]),rules=len(after["built_rules"])))


if __name__=="__main__":
    def load(name):
        return json.loads(gzip.decompress((HERE/(name+".json.gz")).read_bytes()))
    snapshot=load("upstream")
    summary=check(snapshot)
    bundle=load("build")
    summary["resources"]=resource_checks(bundle)
    assert snapshot["inventory"]==json.loads(bundle["files"]["post/read/before.json"]["text"])
    summary["second_owner"]=conditional(load("second-results"),load("second-controls"))
    early=load("after-rules")
    summary["during_target_attempt"]=check(early)
    assert early["inspected"]==snapshot["inspected"]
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
