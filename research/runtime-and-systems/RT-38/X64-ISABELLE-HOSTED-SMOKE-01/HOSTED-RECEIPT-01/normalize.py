"""Retain the checked public Actions provenance fields without account metadata."""

import argparse
import json
from pathlib import Path


def fields(row, *keys):
    return {key: row[key] for key in keys}


def read(path):
    return json.loads(path.read_bytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=Path)
    parser.add_argument("jobs", type=Path)
    parser.add_argument("artifact", type=Path)
    args = parser.parse_args()
    raw_run, raw_jobs, raw_artifact = map(read, (args.run, args.jobs, args.artifact))
    run = fields(raw_run, "id", "run_attempt", "workflow_id", "name", "path", "head_sha", "head_branch",
                 "event", "status", "conclusion", "html_url", "created_at", "run_started_at", "updated_at")
    for role in ("repository", "head_repository"):
        run[role] = fields(raw_run[role], "id", "full_name")
    run["pull_requests"] = []
    for row in raw_run["pull_requests"]:
        retained = fields(row, "number")
        for role in ("head", "base"):
            retained[role] = {"ref": row[role]["ref"], "repo": fields(row[role]["repo"], "id")}
        run["pull_requests"].append(retained)
    jobs = {"total_count": raw_jobs["total_count"], "jobs": []}
    for row in raw_jobs["jobs"]:
        retained = fields(row, "id", "run_id", "run_attempt", "head_sha", "name", "labels", "status", "conclusion",
                          "runner_name", "runner_group_name", "started_at", "completed_at")
        retained["steps"] = [fields(step, "name", "number", "status", "conclusion", "started_at", "completed_at")
                             for step in row["steps"]]
        jobs["jobs"].append(retained)
    artifact = fields(raw_artifact, "id", "name", "size_in_bytes", "digest", "expired",
                      "created_at", "updated_at", "expires_at", "workflow_run")
    print(json.dumps({"run": run, "jobs": jobs, "artifact": artifact}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
