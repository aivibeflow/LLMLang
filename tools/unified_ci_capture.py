"""Normalize offline Actions REST responses and job logs for PR 1069."""
import re

from check_plans import require
from check_required_ci import REQUIRED_SUITES, SHARED_SERVER_CONSUMERS, WORKFLOW

REPO = "aivibeflow/LLMLang"
PR = 1069
HEAD = "implement/adr-073-075"
SCHEMA = "llmlang-required-ci-actions/v2"


def matrix_legs(key, strategy):
    matrix = strategy["matrix"]
    if key == "llmlang-linux-syscalls / rust":
        require(matrix == {"suite": ["general", "callbacks"]} and strategy.get("fail-fast") == "false",
                "review Linux Rust shards")
        return matrix["suite"]
    require(set(matrix) == {"group"} and matrix["group"] and
            len(set(matrix["group"])) == len(matrix["group"]), key)
    return matrix["group"]


def required_jobs(read):
    """Expand the exact local reusable workflows, including all matrix legs."""
    import yaml

    policy = yaml.load(read(str(WORKFLOW)), Loader=yaml.BaseLoader)["jobs"]
    expected = {"scope": "success", "ci-required": "success"}
    for suite in sorted(REQUIRED_SUITES):
        caller = policy[suite]
        path = caller["uses"]
        require(path == f"./.github/workflows/{suite}.yml", "unexpected workflow " + path)
        jobs = yaml.load(read(path[2:]), Loader=yaml.BaseLoader)["jobs"]
        require(jobs, "empty suite " + suite)
        for job, spec in jobs.items():
            key = f"{suite} / {job}"
            require("name" not in spec and spec.get("continue-on-error", "false") == "false", key)
            if job == "build" and suite in SHARED_SERVER_CONSUMERS:
                require(caller["with"]["use-shared-server"] == "true" and
                        spec["if"] == "${{ !inputs.use-shared-server }}" and
                        spec["uses"] == "./.github/workflows/llmlang-server-build.yml", key)
                expected[key] = "skipped"
            elif "strategy" in spec:
                for group in matrix_legs(key, spec["strategy"]):
                    expected[f"{key} ({group})"] = "success"
            else:
                require(key != "llmlang-linux-syscalls / rust", "missing Linux Rust matrix")
                expected[key] = "success"
    require(all(expected.get(f"llmlang-linux-syscalls / rust ({leg})") == "success"
                for leg in ("general", "callbacks")), "missing Linux Rust shard")
    return expected


def normalize(data, pins, expected):
    require(set(data) == {"schema", "run", "jobs", "logs"}, "unexpected Actions envelope")
    require({key.split(" / ")[0] for key in expected} == REQUIRED_SUITES | {"scope", "ci-required"},
            "incomplete suite policy")
    run, listing = data["run"], data["jobs"]
    require(data["schema"] == SCHEMA and run["path"] == str(WORKFLOW) and run["name"] == "Required CI"
            and run["event"] == "pull_request" and run["status"] == "completed"
            and run["conclusion"] == "success", "wrong workflow, event or conclusion")
    repo = run["repository"]
    require(repo["full_name"] == run["head_repository"]["full_name"] == REPO and
            repo["id"] == run["head_repository"]["id"] and type(repo["id"]) is int and repo["id"] > 0,
            "wrong repository scope")
    pr, = run["pull_requests"]
    require(pr["number"] == PR and pr["base"]["repo"]["id"] == pr["head"]["repo"]["id"] == repo["id"]
            and pr["base"]["ref"] == "main" and pr["head"]["ref"] == run["head_branch"] == HEAD
            and pr["base"]["sha"] == pins["main"] and pr["head"]["sha"] == pins["pr_head"] == run["head_sha"],
            "wrong PR or revision")
    require(listing["total_count"] == len(listing["jobs"]) == len(expected), "partial job listing")
    ids = {}
    for job in listing["jobs"]:
        name = job["name"]
        require(name not in ids and type(job["id"]) is int and job["id"] > 0 and job["id"] not in ids.values()
                and type(job["run_id"]) is int and type(job["run_attempt"]) is int
                and job["run_id"] == run["id"] and job["run_attempt"] == run["run_attempt"]
                and job["head_sha"] == run["head_sha"] and job["status"] == "completed"
                and name in expected and job["conclusion"] == expected[name], "invalid job " + name)
        ids[name] = job["id"]
    require(set(data["logs"]) == {str(ids[key]) for key in ("scope", "ci-required")}, "wrong job logs")

    def lines(name):
        raw = data["logs"][str(ids[name])]
        return [re.sub(r"^\S+Z ", "", line).strip() for line in raw.splitlines()]

    scope, gate = lines("scope"), lines("ci-required")
    checked = [scope[i + 1] for i, line in enumerate(scope)
               if line == "[command]/usr/bin/git log -1 --format=%H"]
    require(checked == [pins["candidate"]], "wrong checked-out merge")
    for label, key in [("BASE", "main"), ("HEAD_SHA", "pr_head")]:
        require([line for line in scope if line.startswith(label + ":")] == [label + ": " + pins[key]],
                "wrong scope " + label)
    require([line for line in gate if line.startswith("CI_MODE:")] == ["CI_MODE: full"]
            and gate.count("Required CI passed in full mode.") == 1, "missing full CI gate")
    # The matrix legs above are checked individually, including the two
    # intentionally skipped private builds. Only then summarize parent suites.
    return dict(pins, repository=REPO, pr=PR, event=run["event"], workflow=run["path"], mode="full",
                conclusion=run["conclusion"], run_id=run["id"], run_attempt=run["run_attempt"],
                needs={name: "success" for name in REQUIRED_SUITES | {"scope"}})


def main():
    """Bundle raw offline responses. The pinned preflight validates them separately."""
    import argparse
    import hashlib
    import json
    from pathlib import Path
    from check_unified_acceptance import unique

    parser = argparse.ArgumentParser(description=main.__doc__)
    for option in ("run", "jobs", "scope-log", "gate-log", "output"):
        parser.add_argument("--" + option, type=Path, required=True)
    args = parser.parse_args()
    run = json.loads(args.run.read_bytes(), object_pairs_hook=unique)
    jobs = json.loads(args.jobs.read_bytes(), object_pairs_hook=unique)
    logs = {}
    for name, path in (("scope", args.scope_log), ("ci-required", args.gate_log)):
        job, = [row for row in jobs["jobs"] if row["name"] == name]
        logs[str(job["id"])] = path.read_bytes().decode("utf-8-sig")
    data = dict(schema=SCHEMA, run=run, jobs=jobs, logs=logs)
    raw = (json.dumps(data, sort_keys=True, allow_nan=False) + "\n").encode()
    # Logs may contain private repository or environment information.
    import os
    with os.fdopen(os.open(args.output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as output:
        output.write(raw)
    print(hashlib.sha256(raw).hexdigest(), args.output)


if __name__ == "__main__":
    main()
