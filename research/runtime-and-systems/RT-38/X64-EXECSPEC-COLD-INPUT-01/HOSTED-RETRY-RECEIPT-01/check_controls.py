"""Refuse independent mutations of the archived hosted retry evidence."""

import argparse
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
AUDIT = runpy.run_path(str(HERE / "verify.py"))
BASE = AUDIT["BASE"]


def require_rejection(label, operation, diagnosis):
    try:
        operation()
    except ValueError as failure:
        assert diagnosis in str(failure), (label, str(failure))
        return label
    raise AssertionError(f"accepted mutation: {label}")


def changed_stream(files, transform):
    proof = files["proof/execspec.log"]
    host = files["proof/host.log"]
    changed = transform(proof)
    assert proof != changed and host.count(proof) == 1
    return dict(files, **{"proof/execspec.log": changed, "proof/host.log": host.replace(proof, changed)})


def remove_matching(data, pattern):
    changed, count = re.subn(pattern, b"", data, flags=re.M)
    assert count == 1, (pattern, count)
    return changed


def assessments(metadata):
    run, jobs, artifact = (json.loads((metadata / f"{name}.json").read_bytes())
                           for name in ("run", "jobs", "artifact"))
    job, = jobs["jobs"]
    zip_path = metadata / "hosted-artifact.zip"
    report = AUDIT["verify"](run, job, artifact, zip_path)
    files, _ = BASE["unpack"](run, artifact, zip_path)
    checks = [
        require_rejection("different PR head", lambda: BASE["run_and_job"](
            dict(run, head_sha="0" * 40), job, AUDIT["POLICY"]), "unexpected Actions workflow"),
        require_rejection("altered artifact digest", lambda: BASE["unpack"](
            run, dict(artifact, digest="sha256:" + "0" * 64), zip_path), "artifact digest mismatch"),
    ]
    success = report["verdict"] == "cold_execspec_qualified"
    if "prepared/proof-inputs.sha256" in files:
        manifest = files["prepared/proof-inputs.sha256"]
        stale = (b"1" if manifest[0:1] == b"0" else b"0") + manifest[1:]
        modified = dict(files, **{"prepared/proof-inputs.sha256": stale})
        checks.append(require_rejection("stale prepared input", lambda: BASE["verified_preparation"](modified),
                                        "proof manifest digest mismatch"))
    if not success:
        return checks
    inputs, _ = BASE["verified_preparation"](files)
    for label, transform, diagnosis in (
        ("permissive proof option", lambda data: data.replace(
            b"effective_skip_proofs=false\n", b"effective_skip_proofs=true\n"), "session began without"),
        ("nonempty PDF variants", lambda data: data.replace(
            b"effective_document_variants=<>\n", b"effective_document_variants=<document>\n"),
         "session began without"),
        ("missing external ROOT verification", lambda data: remove_matching(
            data, rb"^src/HOL/ROOT: OK\n"), "session began without"),
        ("missing ExecSpec completion", lambda data: remove_matching(
            data, rb"^Finished ExecSpec \([^\n]+\n"), "did not complete"),
        ("missing heap digest receipt", lambda data: remove_matching(
            data, rb"^[a-f0-9]{64}  /tmp/llmlang-execspec\.[^\n]*/ExecSpec\n"), "fresh ExecSpec heap hash"),
        ("explicit skipped-proof diagnostic", lambda data: data + b"Warning: skipped proof\n",
         "explicit admission"),
    ):
        modified = changed_stream(files, transform)
        checks.append(require_rejection(label, lambda: AUDIT["proof"](modified, inputs, True), diagnosis))
    return checks


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("metadata", type=Path)
    args = cli.parse_args()
    print(json.dumps({"rejected": assessments(args.metadata)}, indent=2))
