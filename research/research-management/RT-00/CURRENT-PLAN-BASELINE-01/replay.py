"""Run the five documented historical checks in isolated Git archives."""

from hashlib import sha256
import importlib.metadata
import io
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tarfile
import tempfile

from audit import BASE, PROVENANCE, git, pinned_json

RT04 = "research/PROTOTYPES/RT-04-01"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
CASES = {
    "scenario-98": (RT04, ("unittest", "-v",
                           "test_rt03_path_model.RT03IndependentPathModelTests."
                           "test_exhaustive_ast_condition_valuations_cover_every_structural_path"), 1),
    "scenario-103": (RT04, ("unittest", "-v", "test_rt03_bounded_solver_worker"), 4),
    "scenario-118": (".", ("unittest", "discover", "-s", RT04, "-p", "test_rt04_atomic_execution.py", "-v"), 7),
    "scenario-29": (GRAPH, ("unittest", "-v", "tests.test_logos_runner"), 15),
    "rt-11": (GRAPH, ("src.binding_build_benchmark", "--cc", "/usr/bin/cc"), None),
}


def replay(case, snapshot, directory):
    working_dir, parameters, expected_tests = CASES[case]
    data = git("archive", snapshot, working_dir) if working_dir != "." else git("archive", snapshot, RT04)
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        archive.extractall(directory, filter="data")
    command = ["python3", "-B", "-m", *parameters]
    result = subprocess.run([sys.executable, *command[1:]], cwd=directory / working_dir,
                            env=os.environ | {"LC_ALL": "C", "PYTHONHASHSEED": "1"},
                            capture_output=True, text=True, timeout=180)
    stdout = result.stdout.replace(str(directory), "<archive>")
    stderr = result.stderr.replace(str(directory), "<archive>")
    checks = {"exit_zero": result.returncode == 0}
    if expected_tests is not None:
        tests = re.search(r"^Ran (\d+) tests? in ", stderr, re.MULTILINE)
        checks["expected_test_count"] = expected_tests
        checks["observed_test_count"] = int(tests[1]) if tests else None
        checks["ok_footer"] = stderr.rstrip().endswith("OK")
    elif result.returncode == 0:
        benchmark = json.loads(stdout)
        phases = benchmark["action_counts"]
        witness = benchmark["unsafe_verification_key_witness"]
        checks["action_phases"] = len(phases)
        checks["both_linkage_modes"] = {phase["linkage"] for phase in phases} == {"exact", "separate"}
        checks["same_caller_compile_input"] = witness["cold"]["compile_input"] == witness["implementation"]["compile_input"]
        checks["different_outputs"] = witness["cold"]["outputs"] != witness["implementation"]["outputs"]
    return {"id": f"plan-baseline-9176a014-{case}-replay-01", "snapshot": snapshot,
            "working_directory": working_dir, "command": command, "exit_code": result.returncode,
            "checks": checks, "stdout": stdout, "stderr": stderr}


def passed(case):
    checks = case["checks"]
    if "expected_test_count" in checks:
        return (checks["exit_zero"] and checks["ok_footer"]
                and checks["observed_test_count"] == checks["expected_test_count"])
    return (checks["exit_zero"] and checks["action_phases"] == 12 and checks["both_linkage_modes"]
            and checks["same_caller_compile_input"] and checks["different_outputs"])


def main(output):
    versions = {name: importlib.metadata.version(name) for name in ("sympy", "mpmath")}
    if versions != {"sympy": "1.14.0", "mpmath": "1.3.0"}:
        raise ValueError(f"historical solver dependency pins differ: {versions}")
    cases = []
    for row in pinned_json(PROVENANCE)["reports"]:
        if row["id"] in CASES:
            with tempfile.TemporaryDirectory(prefix="replay-", dir=output.parent) as path:
                cases.append(replay(row["id"], row["snapshot"], Path(path)))
    receipt = {
        "plan_baseline": BASE,
        "replay_runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "platform": f"{platform.system()} {platform.release()} {platform.machine()}",
        "versions": {"git": git("--version").decode().strip(), "python": platform.python_version(),
                     "cc": subprocess.check_output(["/usr/bin/cc", "--version"], text=True).splitlines()[0],
                     **versions},
        "env": {"LC_ALL": "C", "PYTHONHASHSEED": "1"},
        "per_case_timeout_seconds": 180,
        "runs": cases,
    }
    output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    return 0 if all(map(passed, cases)) else 1


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1]).resolve()))
