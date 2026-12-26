"""One actual wrapped, independently timed historical RT-14 file-state evaluator."""
import json,sys,tempfile,time
from pathlib import Path
import legacy_judge

HERE=Path(__file__).resolve().parent
q=json.load(sys.stdin)
assert q["phase"] in ("qualification","evaluation")
if q["phase"]=="evaluation":
    legacy_judge.ORACLE=json.loads((HERE/"heldout-oracle.json").read_bytes())
with tempfile.TemporaryDirectory(prefix="rt14-scratch-state-") as root:
    wall=time.monotonic_ns();cpu=time.process_time_ns()
    outcome=legacy_judge.grade(q["task"],q["revision"],q["visible"],q["patch"],Path(root))
    grade_ns=time.monotonic_ns()-wall; grade_cpu=time.process_time_ns()-cpu
if q["decoder_refused"]:outcome["status"]="decoder-refusal"
print(json.dumps({"evaluator":"RT-14 pinned file-state grader/CPython child","outcome":outcome,
                  "grade_wall_ns":grade_ns,"grade_process_cpu_ns":grade_cpu,
                  "child_cpu_until_response_ns":time.process_time_ns()},separators=(",",":")))
