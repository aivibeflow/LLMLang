"""Verify the exact archived cold ExecSpec run and its observable boundaries."""

import argparse
from datetime import datetime
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
import runpy
import stat
import subprocess
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
STUDY = HERE.parent
RT = STUDY.parent
ROOT = HERE.parents[4]
POLICY = json.loads((HERE / "protocol.json").read_bytes())
PREDECESSOR = RT / "X64-ISABELLE-HOSTED-SMOKE-01/HOSTED-RECEIPT-01/verify.py"
COMMON = runpy.run_path(str(PREDECESSOR))
require = COMMON["require"]
elapsed = COMMON["elapsed"]
json_data = COMMON["json_data"]
field = COMMON["field"]
MAX = 8 * 1024 * 1024
EXPECTED_FILES = {
    "preparation-host.log", "root-options.json", "prepared/generate.log", "prepared/preparation.json",
    "prepared/proof-inputs.sha256", "proof/host.log", "proof/image-inspect.json",
    "proof/proof-disk-samples.tsv", "proof/execspec.log",
}
SELECTED_STEPS = (
    "Check out the exact PR head",
    "Check the explicit ExecSpec request",
    "Prepare and verify exact upstream X64 inputs",
    "Build the cold upstream ExecSpec session offline",
    "Upload generation, options, build and resource receipts",
)
KERNEL_THEORY = "spec/machine/X64/Kernel_Config.thy"


def sha(data):
    return sha256(data).hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def git_subjects(policy=POLICY, additional_subjects=()):
    workflow = policy["workflow"]
    stem = STUDY.relative_to(ROOT)
    paths = [workflow, *(str(stem / name) for name in (
        "pr-1090.request", "require-request.py", "prepare-hosted.sh", "prepare.py",
        "option-audit.py", "run-hosted.sh", "session.sh",
    ))]
    paths.extend(str(stem / name) for name in additional_subjects)
    head = policy["head"]
    identities = {}
    for path in paths:
        spec = f"{head}:{path}"
        data = git("show", spec)
        identities[path] = {"git_blob": git("rev-parse", spec).decode().strip(), "sha256": sha(data)}
    marker = str(stem / "pr-1090.request")
    parent, = git("show", "-s", "--format=%P", head).decode().split()
    change = git("diff-tree", "--no-commit-id", "--name-status", "--no-renames", "-r",
                 parent, head, "--", marker).decode().strip()
    require(change in {f"A\t{marker}", f"M\t{marker}"}, "the selected request was not newly approved at this head")
    require(re.fullmatch(rb"X64-EXECSPEC-HOSTED-01 REQUEST (?!000)[0-9]{3}\n",
                         git("show", f"{head}:{marker}")), "invalid exact request blob")
    inner = git("show", f"{head}:{stem / 'session.sh'}").decode()
    outer = git("show", f"{head}:{stem / 'run-hosted.sh'}").decode()
    require('-o skip_proofs=false -o quick_and_dirty=false -d . ExecSpec' in inner
            and 'export L4V_ARCH=X64' in inner and 'mktemp -d /tmp/llmlang-execspec.' in inner
            and '--network none' in outer and '--pull=never' in outer
            and '--memory=12g' in outer and '--cpus=2' in outer,
            "pinned command does not request the expected strict isolated session")
    return identities


def run_and_job(run, job, policy=POLICY):
    head = policy["head"]
    require(run["id"] == policy["run"] and run["run_attempt"] == policy["attempt"]
            and run["head_sha"] == head and run["event"] == "pull_request"
            and run["path"] == policy["workflow"], "unexpected Actions workflow or run identity")
    repo = run["repository"]
    require(repo["full_name"] == run["head_repository"]["full_name"] == policy["repository"],
            "unexpected run repository")
    pr, = [row for row in run["pull_requests"] if row["number"] == policy["pull_request"]]
    require(pr["head"]["repo"]["id"] == pr["base"]["repo"]["id"] == repo["id"]
            and pr["base"]["ref"] == "main" and pr["head"]["ref"] == run["head_branch"],
            "unexpected pull request relation")
    require(job["id"] == policy["job"] and job["run_id"] == run["id"]
            and job["head_sha"] == head and job["run_attempt"] == run["run_attempt"]
            and job["name"] == "cold-execspec" and "ubuntu-24.04" in job["labels"]
            and job["runner_group_name"] == "GitHub Actions", "unexpected exact hosted job")
    steps = [step for step in job["steps"] if step["name"] in SELECTED_STEPS]
    require([step["name"] for step in steps] == list(SELECTED_STEPS),
            "missing, duplicated, or reordered expected job steps")
    return {"run_conclusion": run["conclusion"], "job_conclusion": job["conclusion"],
            "job_status": job["status"], "job_wall_seconds": elapsed(job),
            "steps": {step["name"]: {"conclusion": step["conclusion"], "wall_seconds": elapsed(step)}
                      for step in steps}}


def unpack(run, artifact, path):
    relation = artifact["workflow_run"]
    require(artifact["name"] == "rt38-execspec-hosted-1" and relation["id"] == run["id"]
            and relation["head_sha"] == run["head_sha"] and relation["head_branch"] == run["head_branch"]
            and relation["repository_id"] == relation["head_repository_id"] == run["repository"]["id"],
            "unexpected artifact association")
    size = path.stat().st_size
    require(size == artifact["size_in_bytes"] <= MAX, "artifact size disagreement or bound exceeded")
    raw = path.read_bytes()
    require(f"sha256:{sha(raw)}" == artifact["digest"], "artifact digest mismatch")
    files = {}
    with ZipFile(BytesIO(raw)) as archive:
        total = 0
        for entry in archive.infolist():
            mode = entry.external_attr >> 16
            name = entry.filename
            if entry.is_dir():
                require(name.rstrip("/") in {"prepared", "proof"}, "unexpected archive directory")
                continue
            require(name in EXPECTED_FILES and name not in files and entry.orig_filename == name
                    and (entry.create_system != 3 or stat.S_IFMT(mode) in (0, stat.S_IFREG)),
                    "unexpected, duplicate or nonregular archive entry")
            total += entry.file_size
            require(total <= MAX, "expanded ZIP exceeds size bound")
            files[name] = archive.read(entry)
    return files, {"id": artifact["id"], "bytes": size, "digest": artifact["digest"],
                   "members": {name: {"bytes": len(data), "sha256": sha(data)} for name, data in files.items()}}


def manifest(data):
    rows = [re.fullmatch(r"([a-f0-9]{64})  ([A-Za-z0-9./_-]+)", item) for item in data.decode().splitlines()]
    require(all(rows), "malformed proof-input manifest")
    names = [row[2] for row in rows]
    require(len(names) == len(set(names)) == 76 and names == sorted(names), "unexpected manifest inventory")
    return {row[2]: row[1] for row in rows}


def verified_preparation(files):
    recorded = json_data(files["prepared/preparation.json"])
    local = json_data((STUDY / "preparation-first.json").read_bytes())
    for key in ("source_commits", "git_tree_roots", "command", "design_files", "design_bytes",
                "word_setup", "local_isabelle_sessions_executed"):
        require(recorded[key] == local[key], f"prepared {key} differs from local generation")
    for key in local["config"].keys() - {"theory_bytes", "exact_machine_theory_sha256"}:
        require(recorded["config"][key] == local["config"][key], f"prepared configuration differs: {key}")
    data = files["prepared/proof-inputs.sha256"]
    require(sha(data) == recorded["proof_input_manifest_sha256"], "proof manifest digest mismatch")
    hosted = manifest(data)
    known = manifest((STUDY / "first-inputs.sha256").read_bytes())
    require(hosted.keys() == known.keys(), "prepared file set differs")
    require({key for key in hosted if hosted[key] != known[key]} <= {KERNEL_THEORY},
            "prepared generated input differs outside known comment-dependent Kernel_Config")
    require(hosted[KERNEL_THEORY] == recorded["config"]["exact_machine_theory_sha256"],
            "raw exact Kernel_Config metadata differs from manifest")
    option = json_data(files["root-options.json"])
    require(option == json_data((STUDY / "local-root-options.json").read_bytes()), "upstream ROOT option scan differs")
    require(recorded["design_bytes"] == 667617 and len(recorded["design_files"]) == 72,
            "unexpected exact generated design size")
    return hosted, {"verified_manifest_entries": len(hosted), "design_theory_bytes": recorded["design_bytes"],
                    "design_theories": len(recorded["design_files"]), "cold_root_audit": option,
                    "raw_kernel_config_sha256": hosted[KERNEL_THEORY],
                    "exact_manifest_sha256": recorded["proof_input_manifest_sha256"],
                    "generation_wall_milliseconds": recorded["generation_wall_milliseconds"],
                    "generation_max_child_rss_kib": recorded["generation_max_child_rss_kib"],
                    "generation_tool_versions": {key: row["version"] for key, row in recorded["tools"].items()}}


def matched_inputs(text, expected):
    matches = re.findall(r"(?m)^([a-zA-Z0-9./_-]+): OK$", text)
    require(len(matches) == len(expected) and set(matches) == set(expected), "incomplete or unexpected runtime input check")
    return len(matches)


def resource_metrics(host, samples, proof):
    disk = re.findall(r"(?m)^space path=(/.+) available_bytes=(\d+) required_bytes=(\d+)$", host)
    require(len(disk) in {2, 4} and all(int(available) >= int(limit) == 8589934592
                                         for _, available, limit in disk),
            "failed or missing pre/post-pull disk guard evidence")
    middle = len(disk) // 2
    require([row[0] for row in disk[:middle]] == [row[0] for row in disk[middle:]],
            "Docker disk paths differ before and after pull")
    (_, started), (_, finished) = [field(host.splitlines(), name) for name in
                                  ("proof_started_utc", "proof_finished_utc")]
    require(started is not None and finished is not None, "missing prover start or finish")
    start, end = datetime.fromisoformat(started), datetime.fromisoformat(finished)
    wall = (end - start).total_seconds()
    require(0 < wall <= 5500, "unexpected prover wall seconds")
    lines = samples.decode().splitlines()
    require(lines[0] == "epoch_seconds\tavailable_bytes", "invalid observed disk series")
    rows = [tuple(map(int, item.split("\t"))) for item in lines[1:]]
    require(bool(rows) and all(a[0] < b[0] for a, b in zip(rows, rows[1:]))
            and all(start.timestamp() - 2 <= epoch <= end.timestamp() + 2 and available > 0
                    for epoch, available in rows), "invalid or out-of-window disk sample")
    memory = re.findall(r"(?m)^cgroup_metric=memory\.peak\n(\d+)$", proof)
    cpu = re.findall(r"(?m)^cgroup_metric=cpu\.stat\nusage_usec (\d+)$", proof)
    require(len(memory) <= 1 and len(cpu) <= 1, "duplicate cgroup samples")
    peak = int(memory[0]) if memory else None
    require(peak is None or 0 < peak <= 12884901888, "invalid reported memory peak")
    (_, host_mem) = field(host.splitlines(), "docker_reported_host_memory_bytes")
    require(host_mem is not None and int(host_mem) >= 12884901888, "host memory guard was unobserved")
    return {
        "docker_root": disk[0][0], "free_before_pull_bytes": int(disk[0][1]),
        "free_after_pull_bytes": int(disk[middle][1]),
        "pull_change_bytes": int(disk[0][1]) - int(disk[middle][1]),
        "proof_wall_seconds": int(wall), "proof_disk_samples": len(rows),
        "proof_first_sample_free_bytes": rows[0][1],
        "proof_minimum_sampled_free_bytes": min(row[1] for row in rows),
        "proof_sampled_free_space_change_bytes": rows[0][1] - min(row[1] for row in rows),
        "proof_maximum_cgroup_memory_bytes": peak,
        "proof_cgroup_cpu_microseconds": int(cpu[0]) if cpu else None,
        "docker_reported_host_memory_bytes": int(host_mem),
    }


def proof_scope(files, expected):
    host = files["proof/host.log"].decode()
    proof = files["proof/execspec.log"].decode()
    require(host.count(proof) == 1, "inner proof transcript differs from host transcript")
    isolated_host = host.replace(proof, "")
    fields = {}
    order = []
    for key in ("isabelle_version", "architecture", "isabelle_user", "isabelle_user_heaps",
                "isabelle_system_heaps", "effective_skip_proofs", "effective_quick_and_dirty"):
        index, fields[key] = field(proof.splitlines(), key)
        require(index >= 0, f"missing proof field: {key}")
        order.append(index)
    require(order == sorted(order), "proof receipt fields are out of sequence")
    require(fields["isabelle_version"] == "Isabelle2025-2" and fields["architecture"] == "X64",
            "wrong Isabelle release or target")
    require(fields["effective_skip_proofs"] == fields["effective_quick_and_dirty"] == "false"
            and 'ISABELLE_BUILD_OPTIONS=""' in proof, "effective proof mode is unqualified")
    user = fields["isabelle_user"]
    heaps = fields["isabelle_user_heaps"]
    require(re.fullmatch(r"/tmp/llmlang-execspec\.[a-zA-Z0-9]{8}/\.isabelle", user)
            and heaps == user + "/heaps" and fields["isabelle_system_heaps"] == "/home/isabelle/Isabelle/heaps",
            "unexpected user or system heap roots")
    checks = {"host": matched_inputs(isolated_host, expected), "container": matched_inputs(proof, expected)}
    scope = {"effective_options": {key: fields[key] for key in ("effective_skip_proofs", "effective_quick_and_dirty")},
             "workbench": fields["isabelle_version"], "architecture": fields["architecture"],
             "checks": checks}
    return host, proof, heaps, scope


def admission_lines(proof):
    return [line for line in proof.splitlines() if re.search(
        r"\b(?:implicit sorry|admitted proof|skipped proof|proof skipped)\b", line, re.I)]


def failed_proof(files, expected):
    host, proof, _, scope = proof_scope(files, expected)
    require(field(host.splitlines(), "selected_container_exit")[1] == "1"
            and field(proof.splitlines(), "selected_execspec_exit")[1] is None,
            "unexpected failed container or session disposition")
    require("Preparing Word_Lib/document ..." in proof
            and "lualatex: command not found" in proof
            and 'Failed to build document "document"' in proof
            and "Word_Lib FAILED" in proof and "ExecSpec CANCELLED" in proof,
            "the retained negative result is not the selected documentation failure")
    plan = re.findall(r"(?m)^Session [^/\n]+/([^\s]+)", proof)
    started = re.findall(r"(?m)^(?:Building|Running) ([^\s]+) \.\.\.", proof)
    finished = re.findall(r"(?m)^Finished (\S+) \(", proof)
    word_theory = re.findall(r"(?m)^Word_Lib: theory (\S+) 100% ", proof)
    elapsed_line, = re.findall(r"(?m)^(\d+:\d+:\d+) elapsed time, (\d+:\d+:\d+) cpu time,", proof)
    elapsed_seconds = [sum(int(part) * multiplier for part, multiplier in zip(value.split(":"), (3600, 60, 1)))
                       for value in elapsed_line]
    local = json_data((STUDY / "evidence.json").read_bytes())["declared_session_closures"]["ExecSpec"]["local"]
    require(set(local) <= set(plan) and started == ["Word_Lib"] and not finished
            and "Word_Lib.WordSetup" in word_theory and len(word_theory) == len(set(word_theory)),
            "unexpected actual execution boundary in failed transcript")
    oom, = re.findall(r"(?m)^oom_kill (\d+)$", proof)
    require(oom == "0", "first attempt logged an OOM kill")
    scope.update(
        listed_sessions=plan, cold_started=started, cold_finished=finished,
        word_lib_theories_at_reported_100_percent=word_theory,
        missing_tool="lualatex", failure_stage="Word_Lib document production",
        execspec_status="cancelled", heap_sha256_stdout=None,
        isabelle_elapsed_seconds=elapsed_seconds[0], isabelle_cpu_seconds=elapsed_seconds[1],
        oom_kill_count=int(oom), explicit_admission_diagnostics=len(admission_lines(proof)),
        theorem_object_dependency_audits=0,
    )
    return scope


def proof_receipt(files, expected):
    host, proof, heaps, scope = proof_scope(files, expected)
    require(field(proof.splitlines(), "selected_execspec_exit")[1] == "0"
            and field(host.splitlines(), "selected_container_exit")[1] == "0", "nonzero proof or container exit")
    boot = json_data((STUDY / "evidence.json").read_bytes())["declared_session_closures"]["ExecSpec"]
    local, external = set(boot["local"]), set(boot["external"])
    plan = re.findall(r"(?m)^Session [^/\n]+/([^\s]+)", proof)
    started = re.findall(r"(?m)^(?:Building|Running) ([^\s]+) \.\.\.", proof)
    finished = re.findall(r"(?m)^Finished (\S+) \(([^\n]+)$", proof)
    terminal = [name for name, _ in finished]
    require(local | external <= set(plan), "selected dependency missing from actual build plan")
    require(local <= set(started) == set(terminal) <= local | external,
            "unexpected, missing or unfinished cold session")
    require(len(started) == len(terminal) == len(set(terminal)), "duplicate cold session disposition")
    require(not re.search(r"(?m)^(?:Unfinished session\(s\):|\S+ FAILED\b)", proof),
            "proof reports an unfinished or failed session")
    heap_pattern = re.escape(heaps) + r"/[^/\s]+/ExecSpec"
    matches = re.findall(rf"(?m)^([a-f0-9]{{64}})  ({heap_pattern})$", proof)
    require(len(matches) == 1, "missing exact ExecSpec heap hash")
    sizes = re.findall(rf"(?m)^(\d+)\t{re.escape(heaps)}$", proof)
    require(len(sizes) == 1 and int(sizes[0]) > 0, "missing user-heap total size")
    admissions = admission_lines(proof)
    require(not admissions, "prover log contains an explicit admission or skipped-proof diagnostic")
    return dict(scope, listed_sessions=plan, cold_started_and_finished=terminal,
                explicit_admission_diagnostics=len(admissions), heap_sha256_stdout=matches[0][0],
                total_user_heap_tree_bytes=int(sizes[0]), theorem_object_dependency_audits=0)



def verify(run, job, artifact, archive):
    subjects = git_subjects()
    metadata = run_and_job(run, job)
    files, archive_result = unpack(run, artifact, archive)
    require({"root-options.json", "prepared/preparation.json", "prepared/proof-inputs.sha256"} <= files.keys(),
            "missing hosted preparation evidence")
    expected, preparation = verified_preparation(files)
    result = {"git_subjects": subjects, "github": metadata, "artifact": archive_result,
              "preparation": preparation, "scope": "exact hosted upstream ExecSpec only"}
    require(job["status"] == run["status"] == "completed" and set(files) == EXPECTED_FILES,
            "selected completed run lacks required raw receipts")
    image_policy = {"expected_config": POLICY["image_config"], "expected_manifest": POLICY["image_manifest"]}
    result["image"] = COMMON["read_image"](image_policy, files["proof/image-inspect.json"], files["proof/host.log"].decode())
    require(result["image"]["status"] == "checked", "pinned workbench manifest was unobserved")
    if run["conclusion"] != "success" or job["conclusion"] != "success":
        require(job["conclusion"] == run["conclusion"] == "failure"
                and [row["conclusion"] for row in metadata["steps"].values()]
                == ["success", "success", "success", "failure", "success"], "unexpected failure phase")
        result["proof"] = failed_proof(files, expected)
        result["verdict"] = "cold_execspec_not_qualified"
    else:
        require(all(row["conclusion"] == "success" for row in metadata["steps"].values()),
                "successful run has an incomplete required step")
        result["proof"] = proof_receipt(files, expected)
        result["verdict"] = "cold_execspec_qualified"
    result["resources"] = resource_metrics(files["proof/host.log"].decode(),
                                            files["proof/proof-disk-samples.tsv"], files["proof/execspec.log"].decode())
    return result


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("run", "job", "artifact", "archive"):
        cli.add_argument(name, type=Path)
    args = cli.parse_args()
    job = json_data(args.job.read_bytes())
    if "jobs" in job:
        job, = job["jobs"]
    report = verify(json_data(args.run.read_bytes()), job, json_data(args.artifact.read_bytes()), args.archive)
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
