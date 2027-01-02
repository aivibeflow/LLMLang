"""Prospective locked development-only harness. Requires a separate reviewed receipt."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import sys

from compare_readbacks import DEV

def file_hash(path):
    with path.open("rb") as f:return file_digest(f,"sha256").hexdigest()

def main():
    parser=argparse.ArgumentParser()
    for key in ("review","runtime","source","server","scratch","output","model","sampler"):
        parser.add_argument("--"+key,type=Path,required=True)
    parser.add_argument("--freeze-commit",required=True)
    a=parser.parse_args()
    home=Path(__file__).resolve().parent
    boundary=json.loads((home/"development-freeze.json").read_bytes())
    if (boundary["launch_authorized"] is not True or
        boundary["heldout_readiness"]["ordinary_qualified"] is not True):
        parser.exit(2,"Blocked: exact independently attested held-out readiness is absent; no inference.\n")
    reviewed=json.loads(a.review.read_bytes())
    assert len(a.freeze_commit)==40 and all(c in "0123456789abcdef" for c in a.freeze_commit)
    assert reviewed=={"freeze_commit":a.freeze_commit,"freeze_sha256":file_hash(home/"development-freeze.json"),
                      "native_gate":boundary["corrected_native_result"],"authorized_split":"dev",
                      "independent_freeze_review":"passed","heldout_readiness_metadata_review":"passed"}
    assert not (a.source/"draft/examples/0002-echo").exists()
    assert not a.output.exists()
    for key,value in boundary["runtime_stage_file_sha256"].items():
        assert file_hash(a.runtime/key)==value,key
    assert file_hash(a.model)==boundary["public_model_sha256"]
    assert file_hash(a.server)==boundary["ordinary_server_sha256"]
    assert file_hash(a.sampler)==boundary["sampler_sha256"]
    for key,value in boundary["report_inputs_sha256"].items():
        assert file_hash(home/key)==value,key
    v=json.loads((home/"readback-amended.json").read_bytes())
    expected={(r["release_id"],arm):r["prompts"][arm]["sha256"]
              for r in v["release_readbacks"] for arm in r["order"]}
    assert len(expected)==4 and tuple(v["release_order"])==DEV
    sys.path.insert(0,str(a.runtime.resolve()))
    import live
    assert tuple(live.gate.PROJECTS)==DEV and all(p["split"]=="dev" for p in live.gate.PROJECTS.values())
    assert set(live.gate.BASE)==set(DEV)
    original_prompt=live.prompt
    def check_readback(p,name,arm,manifest,history):
        text=original_prompt(p,name,arm,manifest,history)
        if not history:
            assert sha256(text.encode("ascii")).hexdigest()==expected.pop((name,arm)),(name,arm)
        return text
    live.prompt=check_readback
    marker=a.output.with_suffix(a.output.suffix+".started")
    with marker.open("x") as f:
        json.dump({"split":"dev","review":reviewed,"one_run_only":True},f)
        f.write("\n");f.flush();os.fsync(f.fileno())
    sys.argv=[str(a.runtime/"live.py"),"--split","dev"]
    for key in ("source","server","scratch","output","model","sampler"):
        sys.argv.extend(["--"+key,str(getattr(a,key))])
    live.main()
    assert not expected
if __name__=="__main__":main()
