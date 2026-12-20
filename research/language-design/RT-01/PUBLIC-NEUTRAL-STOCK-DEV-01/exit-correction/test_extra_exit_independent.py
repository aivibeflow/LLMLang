"""Isolate the expected-status, stdout and stderr checks without any native input override."""
from copy import deepcopy
import json
import sys
from pathlib import Path

def main():
    sys.path.insert(0,str(Path(sys.argv[1]).resolve()))
    from audit_gate import BASE, PROJECTS, verify_native
    accepted=0; refused_exit=0; refused_stdout=0; refused_stderr=0
    for name,p in PROJECTS.items():
        extra,=p["extra"]
        expect=extra["expected_exit"]
        assert expect==(1 if name=="balance-release-refusal-marker" else 0)
        for baseline in (False,True):
            cases=[]
            for c in BASE[name]:
                stdout=(c.get("stdout") if baseline else p["expected_after"].get(c["id"],c.get("stdout")))
                cases.append({"id":c["id"],"exit":1 if c["exit"]=="nonzero" else c["exit"],
                              "stdout":stdout,"stderr":c.get("stderr",""),"match":True})
            cases.append({"id":extra["id"],"exit":expect,"stdout":extra["before" if baseline else "after"],"stderr":"","match":True})
            verify_native(name,baseline,cases);accepted+=1
            for key,v in (("exit",1-expect),("stdout","00"),("stderr","00")):
                mutated=deepcopy(cases)
                mutated[-1][key]=v
                try:verify_native(name,baseline,mutated)
                except AssertionError:
                    if key=="exit":refused_exit+=1
                    if key=="stdout":refused_stdout+=1
                    if key=="stderr":refused_stderr+=1
                else:raise AssertionError(f"oracle accepted mutation {name} {baseline} {key}")
    assert (accepted,refused_exit,refused_stdout,refused_stderr)==(4,4,4,4)
    print(json.dumps({"positive_explicit_status":accepted,"incorrect_exit_rejected":refused_exit,
                      "incorrect_stdout_rejected":refused_stdout,"incorrect_stderr_rejected":refused_stderr,
                      "model_calls":0,"heldout_runs":0},sort_keys=True,indent=2))
if __name__=="__main__":main()
