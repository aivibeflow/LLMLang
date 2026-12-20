"""Read-only guards behind the measured compatibility split and residual cleanup gap."""
import argparse
from hashlib import sha256
from pathlib import Path
import json
import subprocess

BASE="3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8"
MAIN="153976c60f209f761da543f3a8b7e3e3760287f9"
PRIOR="e963c29017154c23a1f2b66e566d5404dc58b615"
PINS={
"legacy signature identity":{
 "path":"draft/src/library/signature.rs","start":"if let Some(result) = managed_region_type","anchor":"a managed result requires an identical owned region parameter"},
"legacy typed provider compatibility":{
 "path":"draft/src/server/native_region.rs","start":"pub(super) fn check_provider","anchor":"managed reads require runtime domain compatibility"},
"legacy managed backing carrier":{
 "path":"draft/src/server/native_region.rs","start":"fn check_candidate(","anchor":"local managed admission requires copyable records without attached state contracts"},
"exact leaf native proof boundary":{
 "path":"draft/src/server/native_exact_body.rs","start":"fn leaf_declaration","anchor":"exact field operations require an admitted state and cleanup model"},
"implicit cleanup plan condition":{
 "path":"draft/src/server/lib.rs","start":"fn prepare_backend","anchor":"if (cleanup_scope.contains(hash) && !prefix_proofs.contains_key(hash)) || !checks.is_empty()"},
"restricted provider proof does not replace state rows":{
 "path":"draft/src/server/native/provider_cleanup.rs","start":"impl ProviderProof","anchor":"Some(\"public_refinement\")"},
"emission discharges cleanup rows only":{
 "path":"draft/src/server/native/cleanup_verification.rs","start":"pub(super) fn cleanup_subject","anchor":"if row[\"kind\"] != \"structure_cleanup\""},
"ordinary composed constructor has no input parameters":{
 "path":"draft/src/server/state_verification.rs","start":"pub(super) fn composed_construction","anchor":"!signature[\"parameters\"].as_array().is_some_and(Vec::is_empty)"},
"ordinary composed receiver mutates through explicit borrow":{
 "path":"draft/src/server/state_verification.rs","start":"pub(super) fn composed_mutation","anchor":"receiver_type(&receiver[\"type\"])"},
}


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo", type=Path, required=True)
    args=ap.parse_args()
    def git(*argv):
        return subprocess.check_output(["git","-C",str(args.repo),*argv], text=True, timeout=35)

    assert git("rev-parse",BASE+":draft")==git("rev-parse",MAIN+":draft")
    git("merge-base","--is-ancestor",PRIOR,BASE)
    seen={}
    for label,item in PINS.items():
        data=git("show",f"{BASE}:{item['path']}")
        marker=data.index(item["anchor"])
        starts=[m for m in (data.find(item["start"]),) if m>=0]
        if label!="legacy signature identity":
            assert starts and marker>starts[0]
        else:
            assert "let owned_parameter" in data[max(0,marker-800):marker] or "same" in data[max(0,marker-800):marker] or "as_array" in data[max(0,marker-800):marker]
        if label=="restricted provider proof does not replace state rows":
            method=data[starts[0]:data.index("pub(crate) fn attach",starts[0])]
            assert 'Some("structure_cleanup")' in method and 'Some("body_conformance")' in method
            assert 'Some("public_refinement")' in method and "state_contract" not in method
        seen[label]={"path":item["path"],"line":data[:marker].count("\n")+1,
                     "source_sha256":sha256(data.encode()).hexdigest(),"anchored_fragment":item["anchor"]}
    print(json.dumps({"base":BASE,"same_draft_tree_as_main":MAIN,"prior_matrix_reachable":PRIOR,"anchors":seen},
                     sort_keys=True,indent=2))


if __name__=="__main__":
    main()
