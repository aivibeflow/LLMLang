"""Independently verify matched domain compatibility and ordinary request outcomes."""
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import re
import sys

P=json.loads(Path(__file__).with_name("protocol.json").read_bytes())


def verify(receipt):
    assert receipt["baseline"]==P["baseline"]
    result={}
    for tag, layout in P["layouts"].items():
        selected=[row for row in receipt["ordinary"] if row["label"]==tag]
        edits={row["request"]["idempotency_key"]:row for row in selected if row["method"]=="apply_change_set"}
        assert set(edits)=={"declarations","static-peek","static-forward","runtime-typed-and-v1","v2","v3-statically-false"}
        declarations=edits["declarations"]
        ids=declarations["response"]["identities"]
        roles={name:layout[name] for name in ("source","destination")}
        domains=[row for row in declarations["request"]["operations"] if row["op"]=="put_state_contract"]
        assert [d["state_signature"]["compatibility"] for d in domains]==["static","runtime"]
        assert domains[0]["rules"]==domains[1]["rules"]
        assert domains[0]["state_signature"]["roles"]==domains[1]["state_signature"]["roles"]
        inspections=[row["response"] for row in selected if row["method"]=="inspect_workspace"]
        assert len(inspections)==3 and inspections[0]==inspections[1]==inspections[2]
        runtime_setup={r["id"]:r for r in edits["runtime-typed-and-v1"]["request"]["operations"] if r["op"]=="put_function"}
        for receiver in ("peek","forward"):
            static=edits["static-"+receiver]
            source=static["request"]["operations"][0]
            runtime=runtime_setup[receiver]
            assert static["expected_tool_success"] is False and static["request"]["expected_revision"]==inspections[0]["revision"]
            assert runtime["canonical_body"]==source["canonical_body"]
            assert source["signature"].replace(ids["static"],ids["runtime"])==runtime["signature"]
            assert f'"struct_impl_hash":"{ids["record"]}"' in source["signature"]
            assert "managed reads require runtime domain compatibility" in static["response"]["message"]
            assert static["response"]["code"] in ("ValidationFailed","InvalidArguments")
        verified=[x for x in selected if x["method"]=="verify_workspace"]
        commits=[x for x in selected if x["method"]=="commit_workspace"]
        builds=[x for x in selected if x["method"]=="build_package"]
        assert len(verified)==2 and len(commits)==3 and len(builds)==2
        proof_phase_counts=[]
        v2_body={r["id"]:r for r in edits["v2"]["request"]["operations"] if r["op"]=="put_function"}
        for i,(evt,commit,native) in enumerate(zip(verified,commits[:2],builds,strict=True)):
            payload=runtime_setup if i==0 else v2_body
            suffix="_next" if i else ""
            static_body=payload["static_probe"+suffix]["canonical_body"]
            runtime_body=payload["runtime_probe"+suffix]["canonical_body"]
            assert static_body.replace(ids["static"],ids["runtime"])==runtime_body
            vals=tuple(int(s) for s in re.findall(r"draft\.\w+\.balance = (\d+)i64;", static_body))
            assert vals==((7,6) if i==0 else (6,7))
            assert sum(vals)==sum((8,5))==13 and vals[1]>=5
            report=evt["response"]["report"]["report"]
            identity=receipt["layouts"][tag]["versions"][i]["static_impl"]
            all_checks=report["managed_region_checks"]
            actual={row["implementation_hash"] for row in all_checks}
            expected={v["static_impl"] for v in receipt["layouts"][tag]["versions"][:i+1]}
            assert actual==expected and len(all_checks)==3*len(expected)
            checks=[row for row in all_checks if row["implementation_hash"]==identity]
            assert evt["response"]["report"]["ok"]
            assert not report["state_mutation_checks"] and "inferred_effects" not in report
            assert all(row["contract_hash"]==ids["static"] and row["struct_impl_hash"]==ids["record"] and row["role_mapping"]==roles for row in checks)
            assert all(row["status"]=="VERIFIED" for row in checks)
            assert Counter(row["phase"] for row in checks)=={"admission":1,"publication":2}
            assert evt["request"]==commit["request"]
            assert native["request"]["snapshot_id"]==commit["response"]["snapshot_id"]
            assert native["request"]["optimize"] is False
            version=receipt["layouts"][tag]["versions"][i]
            assert version["snapshot"]==commit["response"]["snapshot_id"] and version["outcome"]==0
            assert version["retained_static_subjects"]==sorted(expected)
            ids_at_start=edits["runtime-typed-and-v1"]["response"]["identities"]
            assert {ids_at_start[k] for k in ("peek","forward","runtime_bad")} <= set(report["no_behavioral_obligations"])
            proof_phase_counts.append(dict(Counter(row["phase"] for row in checks)))
        final=commits[-1]
        assert final["response"]["code"]=="VerificationFailed" and final["expected_tool_success"] is False
        evidence=[f["evidence"] for f in final["response"]["verification"]["failures"]
                  if f["kind"]=="managed-publication-rejected" and f["evidence"]["phase"]=="publication"]
        sentinel={"marker":29} if "marker" in layout["fields"] else {}
        assert evidence and all(e["before"]=={f"{roles['source']}.balance":8,f"{roles['destination']}.balance":5,**sentinel}
                                and e["after"]=={f"{roles['source']}.balance":6,f"{roles['destination']}.balance":6,**sentinel}
                                and e["contract_hash"]==ids["static"] for e in evidence)
        assert receipt["layouts"][tag]["v2_archive_unchanged_file_count"]>0
        result[tag]={"ordinary_calls":len(selected),"closed_verified_versions":2,
                     "typed_shared_and_owned_static_refusals":2,"runtime_typed_positive_controls":2,
                     "managed_proof_phase_counts":proof_phase_counts,"invalid_static_publication_boundary":"publication",
                     "native_exits_0":2,"ordinary_contracted_caller_owned_transfer":"not claimed"}
    assert set(result)==set(receipt["layouts"])==set(P["layouts"])
    return result


if __name__=="__main__":
    actual=[json.loads(Path(x).read_bytes()) for x in sys.argv[1:]]
    expanded=[verify(x) for x in actual]
    assert expanded and all(x==expanded[0] for x in expanded)
    refused=[]
    for kind in ("changed-proof-implementation","changed-padded-sentinel","changed-static-authoring-revision"):
        altered=deepcopy(actual[0])
        if kind=="changed-proof-implementation":
            row=next(x for x in altered["ordinary"] if x["method"]=="verify_workspace")
            row["response"]["report"]["report"]["managed_region_checks"][0]["implementation_hash"]="0"*64
        elif kind=="changed-padded-sentinel":
            row=next(x for x in altered["ordinary"] if x["label"]=="padded" and x["method"]=="commit_workspace" and not x["expected_tool_success"])
            row["response"]["verification"]["failures"][0]["evidence"]["after"]["marker"]=30
        else:
            picks=[x for x in altered["ordinary"] if x["method"]=="inspect_workspace"]
            picks[1]["response"]["revision"]+=1
        try:
            verify(altered)
        except AssertionError:
            refused.append(kind)
        else:
            raise RuntimeError("wrong archived evidence was counted: "+kind)
    print(json.dumps({"scoped_outcomes":expanded[0],"offline_faults_refused":refused},sort_keys=True,indent=2))
