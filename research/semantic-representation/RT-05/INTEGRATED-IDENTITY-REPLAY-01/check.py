"""Recheck the SPG and identity evidence used by the integrated RT-05 report."""

from hashlib import sha256
import io
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile

BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT05 = HERE.parent
MIGRATION_BASELINE = "2a780731513f21c0028bf43e94bfae9d37041ac5"
ENV = os.environ | {"LC_ALL": "C", "PYTHONHASHSEED": "37"}
RUNNERS = (
    "SPG-GRANULARITY-01/verify.py",
    "EVIDENCE-GRANULARITY-01/run.py",
    "WIRE-SUITE-01/check.py",
    "STABLE-ID-PUBLICATION-01/check.py",
    "ROLE-CYCLE-BOUNDARY-01/check.py",
    "RECURSIVE-BOUNDARY-01/check.py",
    "DIGEST-MIGRATION-01/run.py",
    "OPERATION-IDENTITY-01/run.py",
)


def call(args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, env=ENV, timeout=180)


def pinned(path):
    right = call(["git", "show", f"{BASE}:{path.relative_to(ROOT)}"])
    if path.read_bytes() != right:
        raise ValueError(f"archive input has changed: {path}")
    return right


def compare_native(ledger):
    codebook = ledger["trace_codebook"]
    if codebook != {"S": ["read", "commit"], "A": ["read", "advance", "commit"], "R": ["commit", "read"]}:
        raise ValueError("unexpected trace encoding")
    checks = []
    for row in ledger["rows"]:
        values = bytes.fromhex(row["result_bytes_hex"])
        traces = row["trace_codes"]
        assert len(values) == 256 and len(traces) == 256
        exact = projected = 0
        for index, (value, code) in enumerate(zip(values, traces, strict=True)):
            advanced = index + 1
            if index == 255:
                advanced = 255 if row["context"] == "saturate" else 0
            exact += (code == "A" and value == advanced) or (code == "S" and value == index)
            projected += code in ("A", "S") and value in (index, advanced)
        if (exact, projected, projected - exact) != (row["member_count"], row["marginal_count"],
                                                      row["wrong_marginal_admissions"]):
            raise ValueError(f"native observation count disagrees: {row['provider']}")
        checks.append({"arithmetic": row["context"], "provider": row["provider"], "inputs": len(values),
                       "joint_admissions": exact, "false_projection_admissions": projected - exact})
    return checks


def replay(lean, output):
    outcomes = {}
    with tempfile.TemporaryDirectory(prefix="migration-", dir=output.parent) as temporary:
        scratch = Path(temporary)
        files = call(["git", "archive", MIGRATION_BASELINE, "research"])
        with tarfile.open(fileobj=io.BytesIO(files)) as archive:
            archive.extractall(scratch, filter="data")
        fixture = (RT05 / "DIGEST-MIGRATION-01").relative_to(ROOT)
        shutil.copytree(ROOT / fixture, scratch / fixture, dirs_exist_ok=True)
        for runner in RUNNERS:
            path = RT05 / runner
            pinned(path)
            reference = pinned(path.parent / "evidence.json")
            argument = scratch / path.relative_to(ROOT) if path.parent.name == "DIGEST-MIGRATION-01" else path
            actual = call([sys.executable, "-B", argument])
            outcome = {"runner_sha256": sha256(path.read_bytes()).hexdigest(),
                       "archived_sha256": sha256(reference).hexdigest(),
                       "observed_sha256": sha256(actual).hexdigest(), "byte_equal": reference == actual}
            if path.parent.name == "OPERATION-IDENTITY-01":
                baseline, current = json.loads(reference), json.loads(actual)
                changed = [key for key in baseline if baseline[key] != current[key]]
                if changed not in ([], ["host"]):
                    raise ValueError(f"native output differs beyond environment: {changed}")
                outcome["archived_host"] = baseline["host"]
                outcome["current_host"] = current["host"]
                outcome["independent_observation_check"] = compare_native(current)
            elif reference != actual:
                raise ValueError(f"archive reproduction failed: {runner}")
            outcomes[runner] = outcome

    theorem = RT05 / "OPERATION-IDENTITY-01/Contract.lean"
    pinned(theorem)
    lean_version = call([lean, "--version"]).decode().strip()
    if "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" not in lean_version:
        raise ValueError("Lean release commit differs")
    axioms = call([lean, "-DwarningAsError=true", theorem])
    if axioms != pinned(theorem.with_name("axioms.txt")):
        raise ValueError("Lean replay axiom output differs")
    result = {"baseline": BASE, "python": platform.python_version(),
              "node": call(["node", "--version"]).decode().strip(), "lean": lean_version,
              "git": call(["git", "--version"]).decode().strip(),
              "gcc": call(["gcc", "--version"]).decode().splitlines()[0],
              "environment": {"LC_ALL": ENV["LC_ALL"], "PYTHONHASHSEED": ENV["PYTHONHASHSEED"]},
              "per_command_timeout_seconds": 180, "digest_migration_archive": MIGRATION_BASELINE,
              "observations": outcomes, "axiom_output": axioms.decode()}
    output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    replay(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
