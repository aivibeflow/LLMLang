"""Reject independently altered public evidence for the documented failed attempt."""

from copy import deepcopy
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
V = runpy.run_path(str(HERE / "verify.py"))
run = json.loads((HERE / "run.json").read_bytes())
jobs = json.loads((HERE / "jobs.json").read_bytes())
job, = jobs["jobs"]
artifact = json.loads((HERE / "artifact.json").read_bytes())
archive = HERE / "hosted-artifact.zip"
files, _ = V["unpack"](run, artifact, archive)
expected, _ = V["verified_preparation"](files)


def altered_proof(old, new):
    result = files.copy()
    prior = result["proof/execspec.log"]
    assert prior.count(old) == 1
    changed = prior.replace(old, new)
    result["proof/execspec.log"] = changed
    result["proof/host.log"] = result["proof/host.log"].replace(prior, changed)
    return result


def reject(operation, diagnosis):
    try:
        operation()
    except ValueError as failure:
        assert diagnosis in str(failure), failure
        return
    raise AssertionError(f"accepted mutation: {diagnosis}")


wrong_head = dict(run, head_sha="0" * 40)
reject(lambda: V["run_and_job"](wrong_head, job), "unexpected Actions workflow")
stale = dict(artifact, digest="sha256:" + "0" * 64)
reject(lambda: V["unpack"](run, stale, archive), "artifact digest mismatch")
changed = deepcopy(files)
changed["prepared/proof-inputs.sha256"] = b"0" + changed["prepared/proof-inputs.sha256"][1:]
reject(lambda: V["verified_preparation"](changed), "proof manifest digest mismatch")
bad_proof = altered_proof(b"effective_skip_proofs=false", b"effective_skip_proofs=true")
reject(lambda: V["failed_proof"](bad_proof, expected), "effective proof mode is unqualified")
bad_proof = altered_proof(b"ExecSpec CANCELLED", b"ExecSpec FINISHED")
reject(lambda: V["failed_proof"](bad_proof, expected), "not the selected documentation failure")
bad_proof = altered_proof(b"oom_kill 0", b"oom_kill 1")
reject(lambda: V["failed_proof"](bad_proof, expected), "logged an OOM kill")
host = files["proof/host.log"].decode()
proof = files["proof/execspec.log"].decode()
disk = files["proof/proof-disk-samples.tsv"].splitlines()
disk[1] = b"1\t90000000000"
reject(lambda: V["resource_metrics"](host, b"\n".join(disk), proof), "out-of-window disk sample")
print(json.dumps({"rejected": ["wrong run head", "wrong artifact digest", "stale generated manifest",
                              "permissive options", "wrong cancellation status", "OOM instead of document failure",
                              "incoherent disk sample"]}, indent=2))
