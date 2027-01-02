"""Match the public required CI jobs to exact workflow files and local test observations."""

import argparse
from ast import literal_eval
from concurrent.futures import ThreadPoolExecutor
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MAIN = "6cde2554e638bd9cd9027eb991c2488b218580ee"
PUSH = "3030a53f7cd86107e3a18ad0d0c2389dc8677c92"
PR_HEAD = "f7848a551848d90c0a0545075fd34c8a88347fbc"
PR_MERGE = "c812e784c70cef0a5109de05ac677529db0a6c01"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RUNS = {"main_push": (49629777508, PUSH, PUSH), "pull_request": (50543767009, PR_HEAD, PR_MERGE)}
REPO = "aivibeflow/LLMLang"
API = f"https://api.github.com/repos/{REPO}"
WORKFLOW = ".github/workflows"
REQUIRED = f"{WORKFLOW}/ci-required.yml"
POLICY = f"{WORKFLOW}/ci-policy.yml"
APPROVAL = f"{WORKFLOW}/external-pr-approval-policy.yml"
TOOL_ARTIFACT = "llmlang-server-ci-binary"
MINIMAL_COMMANDS = (
    "sh", "bash", "mkdir", "rm", "cp", "chmod", "tee", "cat", "git", "cc", "gcc", "as", "ld",
    "ar", "readelf", "objdump", "nm", "strip", "ln", "objcopy", "file", "gcc-ar", "ranlib",
)
MANAGED = {"boogie", "dotnet", "java", "why3"}


def git(*arguments):
    """Read exact Git objects and compare existing trees in place."""
    return subprocess.check_output(["git", *arguments], cwd=ROOT)


def at(revision, path):
    """Read the exact bytes from a known source pin."""
    return git("show", f"{revision}:{path}")


def compare_workflows():
    """Extract current-main workflow sources and match the archived push and PR head blobs."""
    table = {}
    pending = [REQUIRED, POLICY, APPROVAL]
    while pending:
        path = pending.pop()
        if path in table:
            continue
        data = at(MAIN, path)
        assert at(PUSH, path) == at(PR_HEAD, path) == data, path
        workflow = yaml.load(data, Loader=yaml.BaseLoader)
        for row in workflow["jobs"].values():
            local = row.get("uses", "")
            if local.startswith(f"./{WORKFLOW}/"):
                pending.append(local[2:])
        table[path] = (sha256(data).hexdigest(), workflow)
    assert len(table) == 14
    return table


def read_json(url):
    """Read only public GitHub metadata without a credential."""
    with urlopen(url, timeout=25) as reply:
        return json.load(reply)


def hosted_jobs(run_id, ref, merge, table):
    """Check actual hosted job steps and the archive metadata for the fixed run."""
    run = read_json(f"{API}/actions/runs/{run_id}")
    replies = read_json(f"{API}/actions/runs/{run_id}/jobs?per_page=100")
    archives = read_json(f"{API}/actions/runs/{run_id}/artifacts?per_page=100")
    assert run["head_sha"] == ref and run["path"] == REQUIRED and run["status"] == "completed"
    refs = {entry["path"].split("@")[0].removeprefix(REPO + "/"): entry["sha"]
            for entry in run["referenced_workflows"]}
    assert refs == {key: merge for key in table.keys() - {REQUIRED, POLICY, APPROVAL}}, refs
    assert replies["total_count"] == len(replies["jobs"]) == 22
    rows = {}
    for row in replies["jobs"]:
        assert row["head_sha"] == ref
        rows[row["name"]] = {
            "job_id": row["id"], "conclusion": row["conclusion"],
            "steps": {step["name"]: step["conclusion"] for step in row["steps"]},
        }
    staged = {name for name, item in rows.items() if "Run actions/setup-dotnet@v4" in item["steps"]}
    expected = {f"llmlang-server / verification ({group})" for group in ("authoring", "abi", "io", "numeric", "scheduling")}
    expected |= {f"llmlang-linux-syscalls / {job}" for job in ("rust", "packages", "migrations")}
    assert staged == expected
    for name in staged:
        steps = rows[name]["steps"]
        assert rows[name]["conclusion"] == steps["Run actions/setup-dotnet@v4"] == "success"
        assert steps.get("Install Boogie", steps.get("Install Boogie and Z3")) == "success"
    consumers = {name for name, row in rows.items()
                 if "Download the server binary built for this commit" in row["steps"]}
    assert len(consumers) == 7 and all(rows[name]["steps"]["Download the server binary built for this commit"] == "success"
                                        for name in consumers)
    assert rows["llmlang-server-build / build"]["steps"]["Save the server binary for this workflow run"] == "success"
    assert rows["llmlang-native-concurrency / native-concurrency"]["conclusion"] == "success"
    assert rows["llmlang-native-concurrency / native-concurrency"]["steps"]["Run native atomics and hosted threads through MCP"] == "success"
    assert rows["llmlang-server / build"]["conclusion"] == rows["llmlang-linux-syscalls / build"]["conclusion"] == "skipped"
    assert rows["ci-required"]["conclusion"] == run["conclusion"]
    artifact_records = {}
    for name in (TOOL_ARTIFACT, "llmlang-ci-cache-summary", "llmlang-cache-statistics-llmlang-native-concurrency"):
        item, = [entry for entry in archives["artifacts"] if entry["name"] == name]
        assert item["workflow_run"]["id"] == run_id and item["workflow_run"]["head_sha"] == ref
        assert re.fullmatch(r"sha256:[a-f0-9]{64}", item["digest"])
        artifact_records[name] = {key: item[key] for key in ("id", "size_in_bytes", "digest")}
    return {
        "id": run_id, "run_attempt": run["run_attempt"], "event": run["event"], "head_sha": ref,
        "reusable_workflow_source": merge, "started": run["created_at"], "conclusion": run["conclusion"],
        "jobs": rows, "jobs_with_managed_install_steps": sorted(staged),
        "shared_server_consumers": sorted(consumers), "artifacts_api_metadata": artifact_records,
    }


def merge_blobs(table):
    """Fetch the actual PR merge-revision workflow blobs declared in run metadata."""
    def check(path):
        with urlopen(f"https://raw.githubusercontent.com/{REPO}/{PR_MERGE}/{path}", timeout=25) as reply:
            data = reply.read()
        assert sha256(data).hexdigest() == table[path][0], path
        return path
    with ThreadPoolExecutor(max_workers=5) as pool:
        return sorted(pool.map(check, set(table) - {POLICY, APPROVAL}))


def local_workflow_steps(table):
    """Preserve the exact relevant run recipes with their declared CI step guards."""
    prefixes = ("llmlang-server", "llmlang-server-build", "llmlang-linux-syscalls", "llmlang-native-concurrency")
    rows = {}
    for name in prefixes:
        for job, row in table[f"{WORKFLOW}/{name}.yml"][1]["jobs"].items():
            rows[f"{name}/{job}"] = {
                "strategy": row.get("strategy"), "uses": row.get("uses"), "needs": row.get("needs"),
                "steps": [{"name": step.get("name"), "if": step.get("if"), "run": step["run"]}
                          for step in row.get("steps", []) if "run" in step],
            }
    return rows


def archive_access(item):
    """Try a small public artifact ZIP without persisting or printing its signed redirect."""
    url = f"{API}/actions/artifacts/{item['id']}/zip"
    with TemporaryDirectory(prefix="artifact-metadata-") as directory:
        destination = Path(directory) / "archive"
        command = ["curl", "--silent", "--show-error", "--fail", "--max-time", "20",
                   "--max-filesize", str(item["size_in_bytes"] + 1024),
                   "--output", destination, "--write-out", "%{http_code}"]
        locate = subprocess.run([*command, url], capture_output=True, text=True, timeout=25)
        assert locate.returncode == 0 and locate.stdout == "302"
        follow = subprocess.run([*command, "--location", url], capture_output=True, text=True, timeout=25)
        verified = None
        if follow.returncode == 0:
            verified = "sha256:" + sha256(destination.read_bytes()).hexdigest()
            assert verified == item["digest"]
        status_in_diagnostic = re.search(r"(?:response |error: )(\d{3})\b", follow.stderr)
        return {
            "artifact_id": item["id"], "download_api_status": int(locate.stdout),
            "follow_reported_http_status": int(follow.stdout), "follow_curl_exit": follow.returncode,
            "status_in_follow_diagnostic": int(status_in_diagnostic[1]) if status_in_diagnostic else None,
            "direct_zip_sha256": verified,
        }


def public_observation(table):
    """Join live branch rules, historical run observations and exact source projections."""
    branch = read_json(f"{API}/branches/main")
    assert branch["commit"]["sha"] == MAIN and branch["protected"]
    rules = read_json(f"{API}/rules/branches/main")
    rule, = [row for row in rules if row["type"] == "required_status_checks"]
    parameters = rule["parameters"]
    contexts = {item["context"]: item["integration_id"] for item in parameters["required_status_checks"]}
    assert contexts == dict.fromkeys(("ci-required", "ci-policy", "external-pr-approval-policy"), 15368)
    checks = read_json(f"{API}/commits/{PR_HEAD}/check-runs?per_page=100")
    selected = {key: {row["id"]: row["conclusion"] for row in checks["check_runs"] if row["name"] == key}
                for key in contexts}
    assert all(len(value) == 1 for value in selected.values())
    with ThreadPoolExecutor(max_workers=3) as pool:
        work = {name: pool.submit(hosted_jobs, *args, table) for name, args in RUNS.items()}
        merged = pool.submit(merge_blobs, table)
        runs = {key: work[key].result() for key in RUNS}
        merge_paths = merged.result()
    assert runs["main_push"]["conclusion"] == "success" and runs["pull_request"]["conclusion"] == "failure"
    pr_failures = {key: [step for step, outcome in row["steps"].items() if outcome == "failure"]
                   for key, row in runs["pull_request"]["jobs"].items() if row["conclusion"] == "failure"}
    assert pr_failures == {"repository-structure / structure": ["Check tracked repository layout"],
                           "ci-required": ["Require the CI suites for the selected mode"]}
    access = archive_access(runs["pull_request"]["artifacts_api_metadata"]["llmlang-ci-cache-summary"])
    return {
        "main_revision_at_observation": MAIN, "branch_is_protected": True,
        "ruleset_id": rule["ruleset_id"], "required_status_checks": contexts,
        "strict_required_status_checks_policy": parameters["strict_required_status_checks_policy"],
        "required_check_outcomes_at_selected_pr_head": selected,
        "workflow_sha256": {key: value[0] for key, value in table.items()},
        "pr_merge_workflows_confirmed_against_main": merge_paths,
        "static_workflow_run_recipes": local_workflow_steps(table), "hosted_runs": runs,
        "archive_download_probe": access,
    }


def attempted_execs(trace):
    """Reduce an execve trace to executable basenames without recording process inputs."""
    executables = set()
    for path in re.findall(r'execve\("([^"]+)"', trace.read_text()):
        name = Path(path).name
        if not re.fullmatch("[0-9a-f]{64}-linux-x86_64", name):
            executables.add(name)
        else:
            executables.add("<generated Linux executable>")
    return sorted(executables)


def timed_scenarios(directory, prefix):
    """Keep scenario labels and dispositions while omitting clocks and timings."""
    file, = directory.glob(f"{prefix}-*.jsonl")
    rows = [json.loads(line) for line in file.read_text().splitlines()]
    return [{"scenario": row["step"], "status": row["status"]} for row in rows if row["category"] == "scenario"]


def local_projection(stage, tools):
    """Project exact normal workflow executions from the reproduction command's capture directory."""
    binary = tools.server
    with binary.open("rb") as stream:
        binary_sha = file_digest(stream, "sha256").hexdigest()
    assert binary_sha == "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
    assert not git("diff", "--name-only", BUILD, MAIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    policy = ("tools/check_required_ci.py", "draft/build/server/run_timing.py")
    tests = tuple(f"draft/build/server/tests/{name}.py" for name in
                  ("syscall_coverage", "native_build_e2e", "host_threads_target", "atomic_target",
                   "mcp_e2e", "verification_reuse_target"))
    source_hashes = {}
    for path in policy + tests:
        source = at(MAIN, path)
        assert source == (ROOT / path).read_bytes(), path
        source_hashes[path] = sha256(source).hexdigest()
    assert (stage / "policy.exit").read_text().strip() == (stage / "catalog.exit").read_text().strip() == "0"
    catalog = (stage / "catalog.out").read_text().strip()
    assert catalog.startswith("358/358 recorded ")
    stderr = (stage / "authoring.err").read_text()
    refusal = literal_eval(stderr.split("AssertionError: ")[-1].strip())
    assert refusal["report"]["code"] == "VerificationFailed"
    authoring = refusal["report"]["report"]
    assert authoring["status"] == "ERROR" and "Boogie was not found" in authoring["diagnostic"]
    assert (stage / "authoring.exit").read_text().strip() == "1"
    matched = attempted_execs(stage / "exec-authoring-matched.log")
    assert "boogie" in matched and (stage / "authoring-matched.exit").read_text().strip() == "0"
    clean = {
        "authoring": attempted_execs(stage / "exec-authoring.log"),
        "native_concurrency": attempted_execs(stage / "exec-native-retry.log"),
    }
    assert all(set(names).isdisjoint(MANAGED) for names in clean.values())
    outcomes = timed_scenarios(stage / "timings-retry", "native-build-e2e-concurrency")
    assert {"scenario": "check_atomics", "status": "passed"} in outcomes
    assert {"scenario": "hosted thread lifecycle O0", "status": "passed"} in outcomes
    assert {"scenario": "hosted thread lifecycle O3", "status": "passed"} in outcomes
    full_exit = int((stage / "native-retry.exit").read_text())
    native_stderr = (stage / "native-retry.err").read_text()
    if full_exit:
        assert "No space left on device" in native_stderr
        error = "ENOSPC"
    else:
        assert {"scenario": "check_host_threads", "status": "passed"} in outcomes
        error = None
    journal = [json.loads(line) for line in (stage / "native-retry.jsonl").read_text().splitlines()]
    return {
        "source_revision": MAIN, "build_source_revision": BUILD, "server_sha256": binary_sha,
        "prepared_server_size_bytes": binary.stat().st_size, "maintained_test_sha256": source_hashes,
        "filesystem_observation": {
            "workspace_available_bytes": int((stage / "workspace-free.txt").read_text().splitlines()[-1]),
            "dev_shm_mount_options": (stage / "dev-shm-options.txt").read_text().strip().split(","),
        },
        "command_path_allowlist": MINIMAL_COMMANDS, "clean_attempted_exec_basenames": clean,
        "policy_lint_exit": 0, "linux_syscall_catalog_exit": 0, "linux_syscall_catalog": catalog,
        "managed_authoring_probe": {
            "no_managed_tools_full_command_first_failure": timed_scenarios(stage / "timings", "mcp-e2e-authoring"),
            "verification_status": authoring["status"], "diagnostic": authoring["diagnostic"],
            "emitted_boogie_sha256": authoring["boogie_source_sha256"], "first_fixture_with_managed_tools_exit": 0,
            "with_managed_tools_attempted_exec_basenames": matched,
        },
        "native_concurrency": {
            "exact_suite_exit": full_exit, "failure": error, "scenarios": outcomes,
            "cache_journal_rows": len(journal),
            "direct_z3_checks_started_in_cache_journal": sum(
                row["cache_stats"]["direct_z3_checks_started"] for row in journal
            ),
        },
    }


def main():
    """Regenerate the public observation or normalize local reproduction captures."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--local-captures", type=Path)
    parser.add_argument("--server", type=Path)
    args = parser.parse_args()
    if args.local_captures:
        assert args.server
        result = local_projection(args.local_captures, args)
    else:
        result = public_observation(compare_workflows())
    args.output.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
