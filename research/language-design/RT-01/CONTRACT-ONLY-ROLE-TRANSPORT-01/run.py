"""Rehearse exact public role transport and synthetic evaluator admission."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = HERE / "protocol.json"
PIN = json.loads(PROTOCOL.read_text())["repository_revision"]
ARCHIVE = Path("research/language-design/RT-01/CONTRACT-ONLY-PREFLIGHT-01/evidence.json")
ASSIGNMENT = Path("agent-test-tasks/assignment.py")
PROJECT = Path("agent-test-tasks/examples/projects/pricing.py")
BRIEFS = {
    "T56": Path("agent-test-tasks/examples/T56-author-pricing.md"),
    "T57": Path("agent-test-tasks/examples/T57-audit-pricing.md"),
}
FIXED_MARKER = b"synthetic evaluator marker for public rehearsal\n"
SUBMISSIONS = {
    "T56": b"# Synthetic author placeholder\n",
    "T57": b"# Synthetic auditor placeholder\n",
}


def canonical(data):
    """Encode the exact wire object deterministically."""
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode("ascii")


def digest(data):
    """Identify the exact bytes exchanged across one boundary."""
    return sha256(data).hexdigest()


def manifest(files):
    """Reconstruct the file identity without importing the archived CLI."""
    return digest(canonical({name: digest(data) for name, data in files.items()}))


def command(args, **kwargs):
    """Bound every local command and capture its output or error."""
    return subprocess.run(args, check=True, capture_output=True, timeout=20, **kwargs)


def check_pins():
    """Verify current bytes against the named archival Git tree."""
    paths = (ARCHIVE, ASSIGNMENT, PROJECT, *BRIEFS.values())
    actual = {}
    for path in paths:
        baseline = command(["git", "show", f"{PIN}:{path}"], cwd=ROOT).stdout
        current = (ROOT / path).read_bytes()
        assert baseline == current, path
        actual[str(path)] = digest(current)
    previous = json.loads((ROOT / ARCHIVE).read_text())
    for path in (ASSIGNMENT, PROJECT):
        assert previous["sources"][str(path)] == actual[str(path)], path
    return actual, previous["workspace_gates"]


def assign(task, action, workspace):
    """Use the archived CLI only for prepares and expected valid final files."""
    result = command([sys.executable, "-B", ROOT / ASSIGNMENT, task, action, workspace])
    assert not result.stderr
    return json.loads(result.stdout)


def evaluate(args):
    """Admit the frozen task and its exact candidate before opening files."""
    request = json.load(sys.stdin)
    if request["task_id"] != args.task_id or request["candidate_sha256"] != args.candidate_sha256:
        return {"disposition": "identity_refused", "read": []}
    answer = args.candidate.read_bytes()
    marker = args.marker.read_bytes()
    return {
        "disposition": "placeholder_confirmed" if (
            digest(answer) == args.output_sha256 and marker == FIXED_MARKER
        ) else "content_refused",
        "read": ["candidate_output", "inert_evaluator_marker"],
        "output_sha256": digest(answer),
        "marker_sha256": digest(marker),
    }


def evaluation(task, identity, candidate, marker, output):
    """Reconstruct allowed and refused evaluator exchanges in separate processes."""
    command_base = [sys.executable, "-B", __file__, "--evaluate", "--task-id", task,
                    "--candidate-sha256", identity, "--output-sha256", digest(output)]
    absent_candidate = candidate.parent / "must-remain-absent-candidate"
    absent_marker = candidate.parent / "must-remain-absent-marker"
    assert not absent_candidate.exists() and not absent_marker.exists()
    other = "T57" if task == "T56" else "T56"
    altered = ("1" if identity.startswith("0") else "0") + identity[1:]
    rows = {}
    for name, requested_task, requested_identity in (
        ("exact", task, identity), ("changed_task", other, identity),
        ("changed_candidate", task, altered),
    ):
        offered = {"task_id": requested_task, "candidate_sha256": requested_identity}
        inputs = (candidate, marker) if name == "exact" else (absent_candidate, absent_marker)
        result = command([*command_base, "--candidate", inputs[0], "--marker", inputs[1]],
                         input=canonical(offered))
        assert not result.stderr
        rows[name] = {"offered": offered, "decision": json.loads(result.stdout),
                      "input_paths_exist": [path.is_file() for path in inputs]}
    exact = rows["exact"]["decision"]
    assert exact == {"disposition": "placeholder_confirmed",
                     "read": ["candidate_output", "inert_evaluator_marker"],
                     "output_sha256": digest(output), "marker_sha256": digest(FIXED_MARKER)}
    refusal = {"disposition": "identity_refused", "read": []}
    assert all(rows[name]["decision"] == refusal for name in ("changed_task", "changed_candidate"))
    return rows


def replay(task, archived, worker, scratch, marker, evaluator_marker):
    """Compare archived gate receipts to actual restricted descriptor transfer."""
    ordinary = scratch / f"{task}-public"
    prepared = assign(task, "--prepare", ordinary)
    pinned = archived[task]["accepted_shape"]
    assert prepared == {"task_id": task, **pinned}
    output = SUBMISSIONS[task]
    name = prepared["output"]
    (ordinary / name).write_bytes(output)
    accepted = assign(task, "--check", ordinary)

    restricted = scratch / f"{task}-restricted"
    assert assign(task, "--prepare", restricted) == prepared
    brief, project, candidate = (restricted / item for item in ("brief.md", "pricing.py", name))
    inputs = {"brief.md": brief.read_bytes(), "pricing.py": project.read_bytes()}
    assert manifest(inputs) == prepared["baseline_sha256"]
    with brief.open("rb") as brief_fd, project.open("rb") as project_fd, candidate.open("xb") as output_fd:
        descriptors = (brief_fd.fileno(), project_fd.fileno(), output_fd.fileno())
        result = command([worker, *map(str, descriptors), marker, evaluator_marker, output.decode("ascii")],
                         pass_fds=descriptors)
    assert not result.stderr
    assert result.stdout == inputs["brief.md"] + inputs["pricing.py"]
    assert candidate.read_bytes() == output
    after = assign(task, "--check", restricted)
    assert after == accepted == {**prepared, "candidate_sha256": manifest({**inputs, name: output})}
    observed_inputs = {}
    start = 0
    for input_name, data in inputs.items():
        end = start + len(data)
        observed_inputs[input_name] = {"bytes": len(data), "sha256": digest(result.stdout[start:end])}
        start = end
    return {
        "ordinary": accepted,
        "restricted": {"receipt": after, "descriptor_observations": observed_inputs,
                       "output_bytes": len(output), "output_sha256": digest(output),
                       "public_metadata": "permitted_before_filter",
                       "inert_evaluator_metadata": "EACCES_after_filter"},
        "evaluator": evaluation(task, after["candidate_sha256"], candidate, evaluator_marker, output),
    }


def main(args):
    """Compile the fixed fixture and preserve exact transport and decision evidence."""
    assert platform.system() == "Linux" and platform.machine() == "x86_64"
    sources, archived = check_pins()
    with TemporaryDirectory(prefix="llmlang-role-transport-") as temporary:
        scratch = Path(temporary)
        worker, marker, evaluator_marker = (scratch / name for name in ("worker", "public", "evaluator"))
        marker.write_bytes(b"public fixture marker\n")
        evaluator_marker.write_bytes(FIXED_MARKER)
        compile_args = ["-std=c17", "-Wall", "-Wextra", "-Werror", "-O2"]
        command([args.cc, *compile_args, HERE / "worker.c", "-o", worker])
        rows = {task: replay(task, archived, worker, scratch, marker, evaluator_marker) for task in BRIEFS}
        evidence = {
            "protocol_sha256": digest(PROTOCOL.read_bytes()),
            "runner_sha256": digest(Path(__file__).read_bytes()),
            "baseline_revision": PIN,
            "sources": sources,
            "tools": {"compiler": command([args.cc, "--version"]).stdout.decode().splitlines()[0],
                      "flags": compile_args, "python": platform.python_version(),
                      "kernel": platform.release(), "platform": platform.machine()},
            "worker": {"source_sha256": digest((HERE / "worker.c").read_bytes()),
                       "executable_sha256": digest(worker.read_bytes())},
            "rows": rows,
            "counts": {"archived_passes": len(rows),
                       "restricted_passes": len(rows),
                       "checked_descriptors": sum(len(row["restricted"]["descriptor_observations"])
                                                  for row in rows.values()),
                       "metadata_denials": len(rows),
                       "evaluator_admitted": sum(row["evaluator"]["exact"]["decision"]["disposition"]
                                                 == "placeholder_confirmed" for row in rows.values()),
                       "evaluator_refused": sum(decision["decision"]["disposition"] == "identity_refused"
                                                for row in rows.values()
                                                for decision in row["evaluator"].values()),
                       "participant_trials": 0},
        }
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--evaluate", action="store_true")
    parser.add_argument("--task-id")
    parser.add_argument("--candidate-sha256")
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--marker", type=Path)
    parser.add_argument("--output-sha256")
    parsed = parser.parse_args()
    print(json.dumps(evaluate(parsed) if parsed.evaluate else main(parsed), indent=2, sort_keys=True))
