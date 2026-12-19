"""Verify the resumed Logos build records and the restricted arithmetic replay."""

import argparse
import json
from pathlib import Path
import re
import subprocess

from audit import audit, digest

HERE = Path(__file__).resolve().parent
AFFINE = HERE.parent / "AFFINE-CERTIFICATES-01/evidence.json"


def main():
    """Check exact proof and receipt identities and retain the build dispositions."""
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("checkout", "build_log", "nonvacuity_log", "transcript", "affine_receipt"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    previous = json.loads((HERE / "build-provenance.json").read_bytes())
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=args.checkout, text=True).strip()
    dirty = subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=no"],
                                    cwd=args.checkout, text=True).strip()
    assert not dirty and revision == previous["logos_revision"]
    verification = args.checkout / "verification"
    manifest = json.loads((verification / "lake-manifest.json").read_bytes())
    mathlib, = (row["rev"] for row in manifest["packages"] if row["name"] == "mathlib")
    assert mathlib == previous["mathlib_revision"]
    log, witness_log = args.build_log.read_bytes(), args.nonvacuity_log.read_bytes()
    batches = re.split(rb"^==> Rule batch (\d+)/614 \(1 target\(s\)\)$", log, flags=re.M)
    records = []
    for batch, output in zip(batches[1::2], batches[2::2], strict=True):
        jobs = re.findall(rb"^Build completed successfully \((\d+) jobs\)\.$", output, re.M)
        assert len(jobs) == (2 if int(batch) == 614 else 1)
        records.append({"batch": int(batch), "reported_jobs": int(jobs[0])})
    assert [row["batch"] for row in records] == list(range(1, 615))
    assert re.search(rb"(?:Built|Replayed) Cpc\.ApiCorrect\b", batches[-1])
    assert int(jobs[1]) == previous["verification_jobs"]
    assert re.search(rb"(?:Built|Replayed) Cpc\.Proofs\.TypePreservation\.Nonvacuity\b", witness_log)
    witness_jobs, = re.findall(rb"^Build completed successfully \((\d+) jobs\)\.$", witness_log, re.M)
    linked = verification / ".lake/build/lib/lean/Cpc"
    api_source = (args.checkout / "Cpc/ApiCorrect.lean").read_bytes()
    api = (linked / "ApiCorrect.olean").read_bytes()
    witness = (linked / "Proofs/TypePreservation/Nonvacuity.olean").read_bytes()
    assert digest(api_source) == previous["api_correct_source_sha256"]
    assert digest(api) == previous["api_correct_olean_sha256"]
    normalized = audit(args.transcript.read_bytes())
    historic = json.loads((HERE / "evidence.json").read_bytes())
    assert normalized == historic
    affine = args.affine_receipt.read_bytes()
    assert affine == AFFINE.read_bytes()
    print(json.dumps({
        "logos_revision": revision, "lean_revision": previous["lean_revision"], "mathlib_revision": mathlib,
        "successful_rule_batches": len(records), "rule_batch_jobs": records,
        "combined_rule_and_verification_log_sha256": digest(log),
        "verification_jobs": int(jobs[1]), "nonvacuity_build_jobs": int(witness_jobs),
        "nonvacuity_build_log_sha256": digest(witness_log),
        "api_correct_source_sha256": digest(api_source), "api_correct_olean_sha256": digest(api),
        "nonvacuity_olean_sha256": digest(witness), "theorems": normalized["theorems"],
        "lean_stdout_sha256": normalized["lean_stdout_sha256"], "affine_receipt_sha256": digest(affine),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
