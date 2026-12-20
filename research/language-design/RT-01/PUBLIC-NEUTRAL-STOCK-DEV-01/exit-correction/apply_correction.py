"""Materialize a separate, intentionally minimal dev-only fixture correction."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
from shutil import copyfile

H=Path(__file__).resolve().parent
C=json.loads((H/"correction-protocol.json").read_bytes())
ALLOWED=("gate.py","audit_gate.py","native_judge.py","pins.json","projects.json","baseline-cases.json")
def hexsum(x): return sha256(x).hexdigest()
def checked_replace(text,old,new):
    assert text.count(old)==1
    return text.replace(old,new,1)
def main():
    p=argparse.ArgumentParser()
    p.add_argument("original_dev",type=Path)
    p.add_argument("original_public_spec",type=Path)
    p.add_argument("destination",type=Path)
    a=p.parse_args()
    spec=a.original_public_spec.read_bytes()
    assert hexsum(spec)==C["independent_expected_outcomes"]["sha256"]
    assert b"insufficient funds SOURCE DESTINATION 0` and exit status `1`." in spec
    assert b"committed SOURCE DESTINATION 1` and exit status `0`." in spec
    assert not a.destination.exists()
    orig={k:(a.original_dev/k).read_bytes() for k in ALLOWED}
    projects=json.loads(orig["projects.json"])
    assert set(projects)=={x["release"] for x in C["controls"]}
    for row in C["controls"]:
        p=projects[row["release"]]
        assert p["split"]=="dev" and p["package"]=="0010-balance-transfer"
        extra,=p["extra"]
        assert extra["id"]==row["extra_case"] and "expected_exit" not in extra
        args=[bytes.fromhex(x).decode("ascii") for x in extra["args"]]
        assert args==row["args"]
        source,dest,amount=map(int,args)
        assert 0<=source<=2**64-1 and 0<=dest<=2**64-1 and 1<=amount<=2**64-1
        # Public priority: insufficient source before overflow; both selected rows are unambiguous.
        assert dest+amount<=2**64-1
        expected=1 if source<amount else 0
        assert expected==row["expected_exit"]
        extra["expected_exit"]=expected
    restore=json.loads(json.dumps(projects))
    for p in restore.values():
        extra,=p["extra"]
        del extra["expected_exit"]
    assert restore==json.loads(orig["projects.json"])
    new=dict(orig)
    new["projects.json"]=(json.dumps(projects,indent=2)+"\n").encode()
    new["native_judge.py"]=checked_replace(orig["native_judge.py"].decode(),
        '"stderr":"","exit":0,"stdout_sink":"capture"} for x in project["extra"]',
        '"stderr":"","exit":x["expected_exit"],"stdout_sink":"capture"} for x in project["extra"]').encode()
    new["audit_gate.py"]=checked_replace(orig["audit_gate.py"].decode(),
        'expected[z["id"]] = {"exit":0,"stderr":"","stdout":z["before" if old else "after"]}',
        'expected[z["id"]] = {"exit":z["expected_exit"],"stderr":"","stdout":z["before" if old else "after"]}').encode()
    assert {k for k in orig if orig[k]!=new[k]}=={"projects.json","native_judge.py","audit_gate.py"}
    a.destination.mkdir()
    for k,v in new.items(): (a.destination/k).write_bytes(v)
    print(json.dumps({"changed_files":[k for k in ALLOWED if orig[k]!=new[k]],
      "original_sha256":{k:hexsum(x) for k,x in orig.items()},
      "corrected_sha256":{k:hexsum(x) for k,x in new.items()},
      "independently_derived_extra_exits":{x["extra_case"]:x["expected_exit"] for x in C["controls"]},
      "public_spec_sha256":hexsum(spec),"model_calls":0,"heldout_runs":0},indent=2,sort_keys=True))
if __name__=="__main__":main()
