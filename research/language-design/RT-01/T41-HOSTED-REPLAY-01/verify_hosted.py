"""Check the historical T41 API associations, archive and current replay."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
INPUT = HERE.parent / "T41-BINARY-ARITHMETIC-PATHS-01"
ASSOCIATIONS_SHA256 = "bcc92b3efc453440a2c7edadf186cbead2e44f6baf55b0fa956a77adf5d54aaf"
REPLAY_SHA256 = "9b1d8a925ae04d76157ad63724cf6a54f991d5018d240d6922f69568c964f4a3"


def require(test, message):
    if not test:
        raise ValueError(message)


def check_associations(data, projection):
    """Bind the original observation to a second projection of the four API endpoints."""
    require(sha256(projection).hexdigest() == ASSOCIATIONS_SHA256, "unrecognized API records")
    api = json.loads(projection)
    run, job, artifact = api["run"], api["job"], api["artifact"]
    checkout, relation = api["merge_checkout"], artifact["workflow_run"]
    require(run["pull_requests"] == [1090] and run["event"] == "pull_request"
            and run["path"] == ".github/workflows/rt01-t41-exact-replay.yml"
            and run["repository"]["full_name"] == "aivibeflow/LLMLang"
            and run["repository"]["id"] == relation["repository_id"] == relation["head_repository_id"]
            and run["id"] == job["run_id"] == relation["id"]
            and run["run_attempt"] == job["run_attempt"] == 1
            and run["head_sha"] == job["head_sha"] == relation["head_sha"] == checkout["parents"][1]
            and run["head_branch"] == relation["head_branch"], "wrong run, repository or revision")
    require(data["merge_checkout"] == checkout
            and data["run"]["databaseId"] == run["id"]
            and data["run"]["headSha"] == run["head_sha"]
            and data["run"]["workflowName"] == run["name"]
            and data["run"]["event"] == run["event"]
            and data["run"]["url"] == f"https://github.com/aivibeflow/LLMLang/actions/runs/{run['id']}",
            "unrelated checkout or workflow")
    recorded, = data["jobs"]
    require(recorded["databaseId"] == job["id"] and recorded["name"] == job["name"] == "archived-proof"
            and recorded["steps"] == job["steps"], "wrong job or step sequence")
    require(all(step["status"] == "completed" and step["conclusion"] == "success"
                for step in [data["run"], recorded, run, job, *job["steps"]]),
            "incomplete, skipped or unsuccessful proof")
    require(all(data["artifact"][key] == artifact[key] for key in ("name", "id", "digest", "size_in_bytes")),
            "wrong workflow artifact")


def verify_archive():
    """Verify original ZIP contents without fetching Git history or invoking the runner."""
    data = json.loads((HERE / "hosted.json").read_bytes())
    check_associations(data, (HERE / "associations.json").read_bytes())
    expected = data["artifact"]
    raw = (HERE / "hosted-artifact.zip").read_bytes()
    require(len(raw) == expected["size_in_bytes"] and "sha256:" + sha256(raw).hexdigest() == expected["digest"],
            "wrong archive bytes")
    with ZipFile(BytesIO(raw)) as archive:
        identical = {}
        for seed in (37, 91):
            pairs = {f"Captured-{seed}.lean": "Captured.lean", f"replay-{seed}.json": "evidence.json",
                     f"lean-{seed}.json": "lean.json"}
            for entry, source in pairs.items():
                content = archive.read(entry)
                require(content == (INPUT / source).read_bytes(), f"wrong reference: {source}")
                identical[entry] = sha256(content).hexdigest()
        controls = archive.read("identity-controls.txt").decode().splitlines()
        require(controls == ["changed Lean input: refused identity mismatch",
                             "changed checker: refused identity mismatch"], "missing input controls")
        lean = archive.read("lean-version.txt").decode().strip()
        python = archive.read("python-version.txt").decode().strip()
        require(lean == json.loads((INPUT / "lean.json").read_bytes())["lean"]
                and python == "Python 3.12.14", "unexpected tooling")
        require(archive.read("checkout.txt").decode().strip() == data["merge_checkout"]["sha"],
                "wrong checked-out revision")
        require(sorted(archive.namelist()) == sorted((*identical, "checkout.txt", "identity-controls.txt",
                                                     "lean-version.txt", "python-version.txt")), "wrong ZIP member set")
    return {"run": data["run"]["databaseId"], "archive_sha256": expected["digest"],
            "checkout": data["merge_checkout"]["sha"], "exact_members": identical,
            "controls": controls, "lean": lean, "python": python}


def compare_current(replay, proof):
    """Only the digest-checked reader and its dependent capture hash may change."""
    require(sha256((INPUT / "check.py").read_bytes()).hexdigest() == REPLAY_SHA256, "unreviewed reader")
    expected = json.loads((INPUT / "evidence.json").read_bytes())
    expected["files"]["check.py"] = REPLAY_SHA256
    require(replay == (json.dumps(expected, indent=2, sort_keys=True) + "\n").encode(), "changed replay")
    kernel = json.loads((INPUT / "lean.json").read_bytes())
    kernel["capture_sha256"] = sha256(replay).hexdigest()
    require(proof == (json.dumps(kernel, indent=2, sort_keys=True) + "\n").encode(), "changed proof")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare", type=Path, nargs=2, metavar=("REPLAY", "PROOF"))
    args = parser.parse_args()
    result = verify_archive()
    if args.compare:
        compare_current(*(path.read_bytes() for path in args.compare))
    else:
        print(json.dumps(result, indent=2, sort_keys=True))
