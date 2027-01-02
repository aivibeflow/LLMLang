"""Validate one-shot routing and deliberately exercise exact request blobs."""

import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MARKER = HERE.relative_to(ROOT) / "pr-1090.request"
CHECK = HERE / "require-request.py"


def git(directory, *args):
    return subprocess.check_output(["git", "-C", directory, *args], text=True).strip()


def commit(directory, label):
    git(directory, "add", "-A")
    git(directory, "commit", "--quiet", "--allow-empty", "-m", label)
    return git(directory, "rev-parse", "HEAD")


def invoke(directory, head):
    result = subprocess.run(["python3", "-B", CHECK, head], cwd=directory,
                            capture_output=True, text=True, check=False)
    return result.returncode, result.stdout.strip()


def controls():
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        git(root, "init", "--quiet")
        git(root, "config", "user.email", "fixture@example.invalid")
        git(root, "config", "user.name", "Synthetic request fixture")
        commit(root, "Initial fixture commit")
        base = commit(root, "The marker is absent")
        assert invoke(root, base) == (0, "false")
        marker = root / MARKER
        marker.parent.mkdir(parents=True)
        marker.write_text("X64-EXECSPEC-HOSTED-01 REQUEST 001\n")
        requested = commit(root, "New exact request")
        assert invoke(root, requested) == (0, "true")
        assert invoke(root, base)[0] != 0
        unchanged = commit(root, "Another push leaves request unchanged")
        assert invoke(root, unchanged) == (0, "false")
        marker.write_text("X64-EXECSPEC-HOSTED-01 REQUEST 000\n")
        assert invoke(root, commit(root, "Invalid counter"))[0] != 0
        marker.write_text("X64-EXECSPEC-HOSTED-01 REQUEST 002\n\n")
        assert invoke(root, commit(root, "Extra line"))[0] != 0
        marker.unlink()
        marker.symlink_to("/dev/null")
        assert invoke(root, commit(root, "Symlink at request path"))[0] != 0
        marker.unlink()
        assert invoke(root, commit(root, "Removed marker")) == (0, "false")
    return ["absent", "new request", "wrong head", "unchanged request", "zero counter",
            "extra line", "symlink", "removed request"]


def workflow_checks():
    path = ROOT / ".github/workflows/rt38-execspec-hosted.yml"
    workflow = yaml.load(path.read_text(), Loader=yaml.BaseLoader)
    assert workflow["on"] == {"pull_request": {"branches": ["main"], "types": ["synchronize"]}}
    assert workflow["permissions"] == {"contents": "read"}
    job = workflow["jobs"]["cold-execspec"]
    assert job["runs-on"] == "ubuntu-24.04" and job["timeout-minutes"] == "115"
    assert all(text in job["if"] for text in (
        "github.event.pull_request.number == 1090", "github.run_attempt == 1",
        "github.event.pull_request.head.repo.full_name == github.repository",
        "github.repository == 'aivibeflow/LLMLang'",
    ))
    actions = [step["uses"] for step in job["steps"] if "uses" in step]
    assert len(actions) == 2 and all(re.fullmatch(r"actions/(checkout|upload-artifact)@[a-f0-9]{40}", item)
                                     for item in actions)
    assert job["steps"][0]["with"]["persist-credentials"] == "false"
    for step in job["steps"][2:]:
        assert "steps.request.outputs.requested == 'true'" in step["if"]
    for script in HERE.glob("*.sh"):
        subprocess.run(["bash", "-n", script], check=True)
    marker = ROOT / MARKER
    if marker.exists() or marker.is_symlink():
        assert marker.is_file() and not marker.is_symlink()
        assert re.fullmatch(rb"X64-EXECSPEC-HOSTED-01 REQUEST (?!000)[0-9]{3}\n", marker.read_bytes())
    proof = (HERE / "session.sh").read_text()
    host = (HERE / "run-hosted.sh").read_text()
    assert "--network none" in host and "--pull=never" in host and "--memory=12g" in host
    assert "options -b -g" in proof and "-o skip_proofs=false -o quick_and_dirty=false" in proof
    assert 'readonly target=${1:-ExecSpec}' in proof and ' -d . "$target" ' in proof
    assert "memory.peak" in proof and "proof-disk-samples.tsv" in host


if __name__ == "__main__":
    workflow_checks()
    print(json.dumps({"workflow_and_cli_shape": "checked", "request_controls": controls(),
                      "hosted_execspec_runs": 0}, indent=2, sort_keys=True))
