"""Check the optional PR gate with a workflow shape audit and real Git histories."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.relative_to(ROOT)
MARKER = STUDY / "pr-1090.request"
GUARD = STUDY / "require-pr-request.sh"
WORKFLOW = ROOT / ".github/workflows/rt38-isabelle-hosted-smoke.yml"
ORIGIN = "baec4d49a0e241d896e93f73ed8f31bf38046674"
EXPECTED_JOB = (
    "github.event_name == 'workflow_dispatch' || "
    "(github.event_name == 'pull_request' && "
    "github.repository == 'aivibeflow/LLMLang' && "
    "github.event.pull_request.number == 1090 && "
    "github.event.pull_request.head.repo.full_name == github.repository && "
    "github.run_attempt == 1)"
)


def pinned(path):
    return subprocess.check_output(["git", "-C", ROOT, "show", f"{ORIGIN}:{path}"])


def check_workflow():
    data = WORKFLOW.read_bytes()
    workflow = yaml.load(data, Loader=yaml.BaseLoader)
    assert workflow["on"] == {
        "workflow_dispatch": "",
        "pull_request": {"branches": ["main"], "types": ["synchronize"]},
    }
    assert workflow["permissions"] == {"contents": "read"}
    assert set(workflow["jobs"]) == {"qualify-isabelle"}
    job = workflow["jobs"]["qualify-isabelle"]
    assert " ".join(job["if"].split()) == EXPECTED_JOB
    assert job["runs-on"] == "ubuntu-24.04" and job["timeout-minutes"] == "25"
    assert "permissions" not in job
    assert b"secrets." not in data and b"pull_request_target" not in data

    checkout, request, host, upload = job["steps"]
    assert checkout["uses"] == "actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683"
    assert checkout["with"] == {
        "ref": "${{ github.event.pull_request.head.sha || github.sha }}",
        "fetch-depth": "2",
        "persist-credentials": "false",
        "sparse-checkout": str(STUDY),
    }
    assert request["id"] == "request" and request["shell"] == "bash"
    assert request["env"] == {
        "EVENT_NAME": "${{ github.event_name }}",
        "EXPECTED_PR_HEAD": "${{ github.event.pull_request.head.sha }}",
    }
    assert host["if"] == "steps.request.outputs.requested == 'true'"
    assert upload["if"] == "always() && steps.request.outputs.requested == 'true'"

    old = yaml.load(pinned(WORKFLOW.relative_to(ROOT)), Loader=yaml.BaseLoader)
    assert old["on"] == {"workflow_dispatch": ""}
    old_steps = old["jobs"]["qualify-isabelle"]["steps"]
    assert host["run"] == old_steps[1]["run"]
    assert upload["uses"] == old_steps[2]["uses"] and upload["with"] == old_steps[2]["with"]
    # The historical deployment had no changes to Required CI. Later CI work
    # is independent of this optional workflow and has its own policy tests.
    ci = ".github/workflows/ci-required.yml"
    first = "3d06989f8f86a5c6d9a2451547894b5357827a27"
    assert subprocess.check_output(["git", "-C", ROOT, "show", f"{first}:{ci}"]) == pinned(ci)
    for path in (STUDY / "host.sh", STUDY / "prove.sh", STUDY / "require-invalid-proof.sh"):
        assert (ROOT / path).read_bytes() == pinned(path), path
    return request["run"]


def git(repo, *args):
    environment = os.environ | {
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_AUTHOR_DATE": "2026-12-20T00:00:00+00:00",
        "GIT_COMMITTER_DATE": "2026-12-20T00:00:00+00:00",
        "GIT_AUTHOR_NAME": "Smoke Fixture",
        "GIT_COMMITTER_NAME": "Smoke Fixture",
        "GIT_AUTHOR_EMAIL": "smoke@example.invalid",
        "GIT_COMMITTER_EMAIL": "smoke@example.invalid",
    }
    return subprocess.check_output(["git", "-C", repo, *args], env=environment, text=True).strip()


def commit(repo, label):
    git(repo, "add", "--all")
    git(repo, "commit", "-qm", label)
    return git(repo, "rev-parse", "HEAD")


def route(fixture, script, event, expected, output):
    output.unlink(missing_ok=True)
    target = fixture / GUARD
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / GUARD, target)
    result = subprocess.run(
        ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", script],
        cwd=fixture,
        env=os.environ | {"EVENT_NAME": event, "EXPECTED_PR_HEAD": expected, "GITHUB_OUTPUT": str(output)},
        text=True,
        capture_output=True,
        check=False,
    )
    return {
        "exit": result.returncode,
        "output": output.read_text().strip() if output.is_file() else "",
        "diagnostic": result.stderr.strip(),
    }


def check_histories(directory, script):
    repo = directory / "history"
    repo.mkdir()
    git(repo, "init", "-q", "-b", "work")
    git(repo, "config", "core.filemode", "true")
    initial = repo / "ordinary.txt"
    initial.write_text("base\n")
    root = commit(repo, "fixture root")
    marker = repo / MARKER
    marker.parent.mkdir(parents=True)
    marker_file = (ROOT / MARKER).read_bytes()
    assert marker_file == b"X64-ISABELLE-HOSTED-SMOKE-01 REQUEST 001\n"
    output = directory / "gh-output"
    observed = {}

    def evaluate(label, expected, disposition, *, fixture=repo, event="pull_request"):
        actual = route(fixture, script, event, expected, output)
        if disposition == "refused":
            assert actual["exit"] != 0 and actual["output"] == "" and actual["diagnostic"], (label, actual)
        else:
            assert actual == {"exit": 0, "output": f"requested={disposition}", "diagnostic": ""}, (label, actual)
        observed[label] = actual

    # Keep the route helper out of fixture Git history.
    (repo / ".git/info/exclude").write_text("/" + str(GUARD) + "\n")
    evaluate("manual_dispatch", "", "true", event="workflow_dispatch")
    evaluate("root_without_parent", root, "refused")
    marker.write_bytes(marker_file)
    head = commit(repo, "request added")
    git(repo, "branch", "request-head", head)
    evaluate("regular_added", head, "true")
    evaluate("wrong_checked_out_head", root, "refused")
    evaluate("non_commit_argument", "work", "refused")

    marker.unlink()
    marker.symlink_to("ordinary.txt")
    evaluate("uncommitted_marker_symlink_cannot_change_pinned_blob", head, "true")
    marker.unlink()
    marker.write_bytes(marker_file)

    initial.write_text("ordinary edit after marker\n")
    evaluate("unchanged_marker_with_unrelated_push", commit(repo, "ordinary follow-up"), "false")
    marker.with_name("neighbor.request").write_bytes(marker_file)
    evaluate("neighbor_path_only", commit(repo, "neighbor change"), "false")

    marker.write_bytes(marker_file.replace(b"001", b"002"))
    evaluate("regular_changed", commit(repo, "request changed"), "true")
    marker.unlink()
    evaluate("marker_removal", commit(repo, "removed request"), "false")

    marker.symlink_to("neighbor.request")
    evaluate("tracked_marker_symlink", commit(repo, "symlink request"), "refused")
    marker.unlink()
    marker.write_bytes(marker_file)
    marker.chmod(0o755)
    evaluate("tracked_executable_marker", commit(repo, "executable request"), "refused")

    marker.chmod(0o644)
    for name, content in (
        ("zero_request", marker_file.replace(b"001", b"000")),
        ("marker_with_crlf", marker_file.replace(b"\n", b"\r\n")),
        ("marker_missing_final_lf", marker_file[:-1]),
        ("marker_with_an_extra_lf", marker_file + b"\n"),
        ("malformed_request_spelling", marker_file.replace(b"REQUEST", b"REQUESX")),
    ):
        marker.write_bytes(content)
        evaluate(name, commit(repo, name), "refused")

    marker.unlink()
    marker.mkdir()
    (marker / "content").write_bytes(marker_file)
    evaluate("tracked_marker_directory", commit(repo, "request path is a directory"), "refused")
    shutil.rmtree(marker)
    marker.write_bytes(marker_file)
    git(repo, "branch", "other", "HEAD")
    git(repo, "checkout", "-q", "other")
    (repo / "other.txt").write_text("separate branch\n")
    commit(repo, "other parent")
    git(repo, "checkout", "-q", "work")
    initial.write_text("main side\n")
    commit(repo, "work parent")
    git(repo, "merge", "--no-ff", "-m", "merge fixture", "other")
    evaluate("inherited_merge_marker", git(repo, "rev-parse", "HEAD"), "false")

    for depth, expected in ((1, "refused"), (2, "true")):
        clone = directory / f"depth-{depth}"
        git(repo, "clone", "-q", "--sparse", "--branch", "request-head", "--depth", str(depth),
            repo.as_uri(), str(clone))
        git(clone, "sparse-checkout", "set", str(STUDY))
        assert git(clone, "rev-parse", "--is-shallow-repository") == "true"
        evaluate(f"shallow_depth_{depth}", head, expected, fixture=clone)
    return observed


def main():
    script = check_workflow()
    subprocess.run(["bash", "-n", ROOT / GUARD], check=True)
    with TemporaryDirectory(prefix="x64-isabelle-pr-trigger-") as temp:
        cases = check_histories(Path(temp), script)
    receipt = {
        "workflow_checked": True,
        "workflow_sha256": hashlib.sha256(WORKFLOW.read_bytes()).hexdigest(),
        "original_required_ci_byte_identical": True,
        "proof_scripts_byte_identical": True,
        "pr_guard_sha256": hashlib.sha256((ROOT / GUARD).read_bytes()).hexdigest(),
        "marker_sha256": hashlib.sha256((ROOT / MARKER).read_bytes()).hexdigest(),
        "git_cases": cases,
        "hosted_launches": 0,
        "docker_runs": 0,
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
