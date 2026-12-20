"""Check optional workflow shape, marker independence and pinned ASpec input guards."""

from copy import deepcopy
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

import yaml

HERE = Path(__file__).resolve().parent
RT = HERE.parent
ROOT = HERE.parents[3]
SHARED = RT / "X64-EXECSPEC-COLD-INPUT-01"
CHECK = SHARED / "require-request.py"
PREPARE = runpy.run_path(str(HERE / "prepare.py"))
FIRST = PREPARE["LOCAL"]


def git(directory, *args):
    return subprocess.check_output(["git", "-C", directory, *args], text=True).strip()


def commit(directory):
    git(directory, "add", "-A")
    git(directory, "commit", "--quiet", "--allow-empty", "-m", "synthetic request fixture")
    return git(directory, "rev-parse", "HEAD")


def request(directory, ref, aspec):
    rhs = ["ASpec"] if aspec else []
    result = subprocess.run(["python3", "-B", CHECK, ref, *rhs], cwd=directory, text=True,
                            capture_output=True, check=False)
    return result.returncode, result.stdout.strip()


def routing():
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        git(root, "init", "--quiet")
        git(root, "config", "user.name", "Synthetic fixture")
        git(root, "config", "user.email", "fixture@example.invalid")
        commit(root)
        marker = root / HERE.relative_to(ROOT) / "pr-1090.request"
        exec_marker = root / SHARED.relative_to(ROOT) / "pr-1090.request"
        exec_marker.parent.mkdir(parents=True)
        exec_marker.write_text("X64-EXECSPEC-HOSTED-01 REQUEST 003\n")
        only_exec = commit(root)
        assert request(root, only_exec, True) == (0, "false")
        assert request(root, only_exec, False) == (0, "true")
        marker.parent.mkdir(parents=True)
        marker.write_text("X64-ASPEC-HOSTED-01 REQUEST 001\n")
        only_aspec = commit(root)
        assert request(root, only_aspec, True) == (0, "true")
        assert request(root, only_aspec, False) == (0, "false")
        assert request(root, only_exec, True)[0] != 0
        unchanged = commit(root)
        assert request(root, unchanged, True) == (0, "false")
        marker.write_text("X64-EXECSPEC-HOSTED-01 REQUEST 004\n")
        assert request(root, commit(root), True)[0] != 0
        marker.unlink()
        marker.symlink_to("/dev/null")
        assert request(root, commit(root), True)[0] != 0
    return ["ExecSpec-only", "ASpec-only", "wrong head", "unchanged marker", "wrong marker family", "symlink"]


def rejects(operation, diagnostic):
    try:
        operation()
    except ValueError as error:
        assert diagnostic in str(error)
        return
    raise ValueError("accepted altered evidence")


def recorded_input_controls():
    canonical = PREPARE["expected_receipt"]()
    sibling = json.loads((FIRST.parent.parent / "second/receipt.json").read_bytes())
    PREPARE["compare_documents"](canonical, sibling)
    PREPARE["compare_design"](canonical["execspec_projection"], sibling["execspec_projection"])
    other = deepcopy(sibling)
    other["generated"]["spec/abstract/document/gitrev.tex"]["bytes"] += 1
    rejects(lambda: PREPARE["compare_documents"](canonical, other), "generated version or revision")
    other = deepcopy(sibling)
    other["root_direct_documents"].remove("spec/abstract/document/X64/ARCH.tex")
    rejects(lambda: PREPARE["compare_documents"](canonical, other), "ROOT metadata differs")
    other = deepcopy(sibling["execspec_projection"])
    other["files"]["spec/design/API_H.thy"]["sha256"] = "0" * 64
    rejects(lambda: PREPARE["compare_design"](canonical["execspec_projection"], other), "bytes changed")
    other["machine_file"] = "spec/design/API_H.thy"
    rejects(lambda: PREPARE["compare_design"](canonical["execspec_projection"], other), "unexpected machine file")
    other = deepcopy(sibling["execspec_projection"])
    other["machine_metadata_normalized"].clear()
    rejects(lambda: PREPARE["compare_design"](canonical["execspec_projection"], other), "incomplete machine metadata")
    return ["generated Git revision", "missing X64 ARCH document", "changed generated API input"]


def workflow():
    file = ROOT / ".github/workflows/rt38-aspec-hosted.yml"
    policy = yaml.load(file.read_text(), Loader=yaml.BaseLoader)
    assert policy["on"] == {"pull_request": {"branches": ["main"], "types": ["synchronize"]}}
    assert policy["permissions"] == {"contents": "read"}
    job = policy["jobs"]["cold-aspec"]
    assert job["runs-on"] == "ubuntu-24.04" and job["timeout-minutes"] == "115"
    assert "github.event.pull_request.number == 1090" in job["if"]
    assert "github.event.pull_request.head.repo.full_name == github.repository" in job["if"]
    assert "github.run_attempt == 1" in job["if"]
    actions = [step["uses"] for step in job["steps"] if "uses" in step]
    assert len(actions) == 2 and all(re.fullmatch(r"actions/(checkout|upload-artifact)@[a-f0-9]{40}", item)
                                     for item in actions)
    checkout, guard = job["steps"][:2]
    assert checkout["with"]["persist-credentials"] == "false"
    assert checkout["with"]["ref"] == guard["env"]["EXPECTED_PR_HEAD"] == "${{ github.event.pull_request.head.sha }}"
    assert checkout["with"]["fetch-depth"] == "2"
    assert 'require-request.py" "$EXPECTED_PR_HEAD" ASpec' in guard["run"]
    assert all("steps.request.outputs.requested == 'true'" in step["if"] for step in job["steps"][2:])
    host = (SHARED / "run-hosted.sh").read_text()
    guest = (SHARED / "session.sh").read_text()
    assert 'ASpec) checkout_mount="$source_root/l4v"' in host and 'dst=$checkout_mount,readonly' in host
    assert "--network none" in host and "--pull=never" in host and "--memory=12g" in host
    assert 'cmp -s spec/abstract/document/git-root.tex <(printf \'%s\' "$PWD")' in guest
    assert "document_variants=" in guest and "-o skip_proofs=false -o quick_and_dirty=false" in guest
    for file in (SHARED / name for name in ("prepare-hosted.sh", "run-hosted.sh", "session.sh")):
        subprocess.run(["bash", "-n", file], check=True)


if __name__ == "__main__":
    workflow()
    print(json.dumps({"workflow_and_shell_shape": "validated", "request_marker_controls": routing(),
                      "recorded_input_mutations_rejected": recorded_input_controls(),
                      "hosted_aspec_runs": 0}, indent=2, sort_keys=True))
