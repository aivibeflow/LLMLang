"""Check the official X64 CI metadata without treating it as a local proof replay."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import subprocess
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
L4V = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
RELEASE = "f412116c93f43eb4d0726e3ddc06a5b42f2bb952"
PIN = "d5f1ed814c9d06e6f0f037c9c0eef24a93618a72"
PROOF_WORKFLOW = ".github/workflows/proof-deploy.yml"
WORKFLOW_BLOB = "7395142e33e46f060578c6ac631a2706d7df2d94"
RUNS = (40997518952, 40998086597, 41129766894)
ARTIFACTS = (12951684430, 12952412105)
JOB_FIELDS = ("id", "name", "head_sha", "conclusion", "started_at", "completed_at", "html_url")
RUN_FIELDS = ("id", "head_sha", "event", "path", "conclusion", "created_at", "html_url")
ARTIFACT_FIELDS = ("id", "name", "size_in_bytes", "digest", "expired")


def api(relative):
    """Read a public upstream metadata object using the existing GitHub CLI."""
    return json.loads(subprocess.check_output(["gh", "api", f"repos/seL4/l4v/{relative}"]))


def select(row, fields):
    """Keep only the evidence fields needed for provenance and scope review."""
    return {field: row[field] for field in fields}


def capture():
    """Retrieve selected fixed historical run and artifact metadata, excluding log redirects."""
    runs = {}
    for run_id in RUNS:
        run = api(f"actions/runs/{run_id}")
        response = api(f"actions/runs/{run_id}/jobs?per_page=100")
        jobs = [select(row, JOB_FIELDS) | {"steps": [select(step, ("name", "conclusion")) for step in row["steps"]]}
                for row in response["jobs"] if row["name"] in ("Proof (X64)", "Proof (X64, 1)")]
        runs[str(run_id)] = select(run, RUN_FIELDS) | {"x64_jobs": sorted(jobs, key=lambda row: row["name"])}
    artifacts = []
    for artifact_id in ARTIFACTS:
        row = api(f"actions/artifacts/{artifact_id}")
        artifacts.append(select(row, ARTIFACT_FIELDS) | {"run": select(row["workflow_run"], ("id", "head_sha"))})
    url = f"https://raw.githubusercontent.com/seL4/l4v/{L4V}/{PROOF_WORKFLOW}"
    with urlopen(url, timeout=20) as response:
        workflow = response.read(32769)
    assert len(workflow) <= 32768
    assert sha1(f"blob {len(workflow)}\0".encode() + workflow).hexdigest() == WORKFLOW_BLOB
    return {"runs": runs, "artifacts": artifacts, "workflow_source": workflow.decode()}


def derive(raw):
    """Validate the commit, upstream scope and exact success dispositions of the selected jobs."""
    archives = raw["artifacts"]
    assert {row["id"] for row in archives} == set(ARTIFACTS)
    for item in archives:
        assert item["run"] == {"id": RUNS[0], "head_sha": L4V}
        assert item["digest"].startswith("sha256:") and item["size_in_bytes"] > 200_000_000
    assert set(raw["runs"]) == set(map(str, RUNS))
    jobs = 0
    for run_id, run in raw["runs"].items():
        assert run["id"] == int(run_id) and run["head_sha"] == L4V and run["path"] == PROOF_WORKFLOW
        assert run["conclusion"] == "success"
        assert run["event"] == ("push" if int(run_id) == RUNS[0] else "repository_dispatch")
        assert [job["name"] for job in run["x64_jobs"]] == ["Proof (X64)", "Proof (X64, 1)"]
        for job in run["x64_jobs"]:
            assert job["head_sha"] == L4V and job["conclusion"] == "success"
            phases = {step["name"]: step["conclusion"] for step in job["steps"]}
            assert phases["Proofs"] == phases["Upload logs"] == "success"
            jobs += 1
    workflow = raw["workflow_source"].encode()
    assert sha1(f"blob {len(workflow)}\0".encode() + workflow).hexdigest() == WORKFLOW_BLOB
    anchors = ("manifest: devel.xml", "uses: seL4/ci-actions/aws-proofs@master",
               "arch: [ARM, ARM_HYP, AARCH64, RISCV64, X64]", "num_domains: ['1', '']",
               "L4V_ARCH: ${{ matrix.arch }}", "xml: ${{ needs.code.outputs.xml }}")
    source_lines = workflow.decode().splitlines()
    locations = {}
    for anchor in anchors:
        lines = [i for i, text in enumerate(source_lines, 1) if anchor in text]
        assert lines
        locations[anchor] = lines
    return {"llmlang_base_revision": PIN, "l4v_revision": L4V, "release_manifest_revision": RELEASE,
            "official_x64_success_jobs": jobs, "run_ids": RUNS, "artifact_ids": ARTIFACTS,
            "workflow_git_blob": WORKFLOW_BLOB, "workflow_sha256": sha256(workflow).hexdigest(),
            "workflow_anchor_lines": locations, "python": platform.python_version(),
            "local_sessions_replayed": 0,
            "limits": ["workflow dispatch uses frozen devel.xml inputs whose contents were not recovered",
                       "proof action has a floating master reference in the workflow",
                       "job log redirects were forbidden in the research executor"]}


def main():
    """Recheck the archived result or compare a fresh public metadata capture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--capture", type=Path)
    args = parser.parse_args()
    if args.capture:
        raw = capture()
        args.capture.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    else:
        raw = json.loads((HERE / "metadata.json").read_bytes())
    print(json.dumps(derive(raw), sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
