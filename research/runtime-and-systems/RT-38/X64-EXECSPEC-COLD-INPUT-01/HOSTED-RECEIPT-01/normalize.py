"""Retain only the public Actions fields used by the receipt verifier."""

import argparse
import json
from pathlib import Path


def pick(data, names):
    return {name: data[name] for name in names.split()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("downloaded_api", type=Path)
    parser.add_argument("normalized_api", type=Path)
    args = parser.parse_args()
    raw = {kind: json.loads((args.downloaded_api / f"{kind}.json").read_bytes())
           for kind in ("run", "jobs", "artifact")}
    run = raw["run"]
    run_subset = pick(run, "id run_attempt head_sha path event status conclusion head_branch")
    run_subset["repository"] = pick(run["repository"], "full_name id")
    run_subset["head_repository"] = pick(run["head_repository"], "full_name")
    run_subset["pull_requests"] = [
        {"number": item["number"], **{side: {"ref": item[side]["ref"], "repo": pick(item[side]["repo"], "id")}
                                    for side in ("head", "base")}}
        for item in run["pull_requests"]
    ]
    jobs = []
    for job in raw["jobs"]["jobs"]:
        data = pick(job, "id run_id head_sha run_attempt name labels runner_group_name status conclusion started_at completed_at")
        data["steps"] = [pick(step, "name conclusion started_at completed_at") for step in job["steps"]]
        jobs.append(data)
    artifact = raw["artifact"]
    artifact_subset = pick(artifact, "id name size_in_bytes digest")
    artifact_subset["workflow_run"] = pick(artifact["workflow_run"], "id head_sha head_branch repository_id head_repository_id")
    args.normalized_api.mkdir(parents=True, exist_ok=True)
    for kind, value in {"run": run_subset, "jobs": {"jobs": jobs}, "artifact": artifact_subset}.items():
        (args.normalized_api / f"{kind}.json").write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
