"""Check retained joins and replay the exact reference proof independently of the daemon."""
import gzip
import hashlib
import json
import os
from pathlib import Path
from copy import deepcopy
import subprocess
import sys
import re
import tempfile
import time

import gate

HERE = Path(__file__).resolve().parent


def rebuild(subject):
    # Reconstruct using the closed reference profile, never compile a packet as supplied.
    source = subject["body"]
    assert source in ("{ return n + 1; }","{ return n + 2; }")
    assert subject["signature"] == "(n: I64) -> I64"
    total = ["add","input",["literal",int(re.search(r"\+ (\d+);",source)[1])]]
    paths = [dict(guard=[[["i64",total],True]],exit=["returned",total],cell=total),
             dict(guard=[[["i64",total],False]],exit="overflow",cell="entry_cell")]
    template = (HERE/"Proof.lean.in").read_text()
    return (template.replace("@source@",json.dumps(source))
            .replace("@signature@",json.dumps(subject["signature"]))
            .replace("@paths@",gate.closure["path_list"](paths)))


def audit(data, work):
    result = {"modules":gate.prepare(work)}
    stock, strict = data["stock"],data["overlay"]
    assert len(stock["cases"]) == 8 and len(strict["cases"]) == 33
    assert stock["bpl"] == strict["bpl"]
    assert stock["subjects"].keys() == strict["subjects"].keys()
    for name, subject in strict["subjects"].items():
        assert subject == stock["subjects"][name]
    for run in [stock,strict]:
        assert run["recovered"] == run["cases"][-1]["after"]
        for group in ["packets","catalogs"]:
            for key,value in run[group].items():
                assert key == gate.digest(value)
        for key,bpl in run["bpl"].items():
            assert key == hashlib.sha256(bpl.encode()).hexdigest()
        for row in run["cases"]:
            assert row["before"] in run["catalogs"] and row["after"] in run["catalogs"]
            if "published" not in row:
                assert row["before"] == row["after"]
            else:
                snapshot = row["answer"]["snapshot_id"]
                assert run["catalogs"][row["after"]]["snapshots"][snapshot] == gate.digest(row["published"])
    proof = rebuild(strict["subjects"]["current"])
    accepted = []
    for row in strict["cases"]:
        if row["case"] == "wrong":
            assert "gate" not in row
            continue
        event = row["gate"]
        assert event["result"] == row["expected"]
        if "expected" not in event:
            assert event["result"] == "REQUIREMENTS_REVIEW"
            continue
        p = strict["packets"][event["expected"]]
        request = event["request"]
        assert p["subject"]["revision"] == request["revision"] == row["revision"]["expected_revision"]
        assert p["subject"]["workspace"] == request["workspace"] == row["revision"]["workspace_id"]
        live = deepcopy(request["program"])
        for name in ("verification_obligations","verification_runs"):
            del live["tables"][name]
        assert p["subject"]["program"] == live
        if "published" in row:
            published = deepcopy(row["published"])
            for name in ("verification_obligations","verification_runs"):
                del published["tables"][name]
            assert published == live
        assert p["certificate"] == proof
        assert p["tools"]["hashes"]["server"] == strict["server"]
        assert p["tools"]["hashes"]["lean"] == gate.sha(gate.lean)
        assert p["requirement"] == gate.sha(HERE/"requirement.json") and p["assumptions"] == []
        assert p["backend"]["bpl"] == request["report"]["boogie_source_sha256"] in strict["bpl"]
        assert [x["role"] for x in p["obligations"]] == ["success","overflow"]
        assert all("theorem "+x["role"]+" "+x["query"]+" := by\n"+x["proof"] in proof
                   for x in p["obligations"])
        if event["result"] == "ACCEPTED":
            assert event["received"] == event["expected"]
            accepted.append(event)
        elif "received" in event:
            assert event["received"] in strict["packets"]
            assert (event["received"] == event["expected"]) == (event["result"] == "TIMEOUT")
    assert len(accepted) == 5
    assert accepted[-3]["expected"] == accepted[-2]["expected"] == accepted[-1]["expected"]
    assert accepted[0]["expected"] != accepted[-1]["expected"]
    partial = proof.split("theorem overflow")[0] + "#print axioms success\n"
    for row in strict["cases"]:
        if row["case"] in ("missing-overflow","swap-after-preview"):
            event = row["gate"]
            packet = strict["packets"][event["received"]]
            assert packet["obligations"] == strict["packets"][event["expected"]]["obligations"][:1]
            assert packet["certificate"] == partial
    (work/"Partial.lean").write_text(partial)
    result["success_only"] = gate.closure["compile"](gate.lean,work,"Partial")
    assert result["success_only"] == strict["success_only"]
    (work/"Proof.lean").write_text(proof)
    start = time.monotonic_ns()
    lines = gate.closure["compile"](gate.lean,work,"Proof")
    result["replay"] = gate.meter(start)
    result["audit"] = lines
    assert all(lines == event["audit"] for event in accepted)
    wrong = strict["subjects"]["wrong"]
    assert wrong["body"] == "{ return n + 2; }"
    (work/"Witness.lean").write_text(f'''import Closure
open NativeVCGPaths
theorem zero :
    (NativeVIRDecoder.decode {json.dumps(wrong["signature"])} {json.dumps(wrong["body"])}).map
      (fun b => NativeVIRDecoder.meaning b ⟨0, 0⟩) =
      some ⟨.returned 2, 2⟩ := by rfl
#print axioms zero
''')
    result["zero"] = gate.closure["compile"](gate.lean,work,"Witness")
    (work/"Wrong.lean").write_text(rebuild(wrong))
    check = subprocess.run([gate.lean,"-DwarningAsError=true","Wrong.lean"],cwd=work,
                           env={"LEAN_PATH":str(work)},text=True,capture_output=True,timeout=55)
    assert check.returncode != 0 and "unsolved goals" in check.stdout
    result["rejected_wrong_proof"] = check.stdout
    return result


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(sys.argv[1])
        report = audit(json.loads(gzip.decompress(file.read_bytes())),Path(tmp)/"replay")
        print(json.dumps(dict(evidence_sha256=gate.sha(file),**report),indent=2))
