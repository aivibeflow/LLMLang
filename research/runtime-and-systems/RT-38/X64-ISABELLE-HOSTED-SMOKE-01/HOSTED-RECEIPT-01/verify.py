"""Check exact hosted Isabelle receipts against Git and recorded Actions API data."""

import argparse
from datetime import datetime
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
EXPECTED_JOB = "qualify-isabelle"
STEPS = (
    "Check out the exact selected revision",
    "Check for a requested smoke run",
    "Qualify the pinned Isabelle workbench",
    "Upload qualification receipt",
)
REQUIRED_FILES = {"host.log", "image-inspect.json", "proof.log"}
PULL_MIN = 8589934592
RUN_MIN = 268435456
MAX_BYTES = 32 * 1024 * 1024
SHORTCUTS = {
    "QUICK_AND_DIRTY", "AINVS_QUICK_AND_DIRTY", "CREFINE_QUICK_AND_DIRTY", "REFINE_QUICK_AND_DIRTY",
    "SKIP_AINVS_PROOFS", "SKIP_DUPLICATED_PROOFS", "SKIP_REFINE_PROOFS", "SORRY_BITFIELD_PROOFS",
    "SORRY_MODIFIES_PROOFS",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_map(pairs):
    mapping = dict(pairs)
    require(len(pairs) == len(mapping), "duplicate JSON member")
    return mapping


def json_data(raw):
    return json.loads(raw, object_pairs_hook=unique_map)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def source_check(policy):
    head = policy["baseline"]
    names = policy["git_subjects"]
    for path, identity in names.items():
        subject = f"{head}:{path}"
        require(git("rev-parse", "--verify", subject).decode().strip() == identity["blob"],
                f"unexpected Git blob: {path}")
        require(sha(git("cat-file", "blob", subject)) == identity["sha256"],
                f"unexpected source bytes: {path}")
    marker = next(path for path in names if path.endswith("/pr-1090.request"))
    (parent,) = git("show", "-s", "--format=%P", head).decode().split()
    entries = git("diff-tree", "--no-commit-id", "--name-status", "--no-renames", "-r",
                  parent, head, "--", marker).decode().splitlines()
    require(entries in ([f"A\t{marker}"], [f"M\t{marker}"]), "last commit did not add or modify the marker")
    tree = git("ls-tree", "--full-tree", head, "--", marker).decode()
    require(tree == f"100644 blob {names[marker]['blob']}\t{marker}\n", "nonregular request path")
    require(re.fullmatch(rb"X64-ISABELLE-HOSTED-SMOKE-01 REQUEST (?!000)[0-9]{3}\n",
                         git("cat-file", "blob", names[marker]["blob"])), "invalid pinned marker bytes")
    return {"head": head, "parent": parent, "checked_sources": len(names), "request_change": entries[0][0]}


def check_run(policy, run, jobs):
    expected = policy["expected_repository"]
    expected_head = policy["baseline"]
    require(run["id"] == policy["expected_run"] and run["run_attempt"] == policy["expected_attempt"],
            "unexpected Actions run or attempt")
    require(run["head_sha"] == expected_head and run["path"] == policy["expected_workflow"]
            and run["event"] == "pull_request", "unexpected Actions workflow revision or event")
    require(run["repository"]["full_name"] == run["head_repository"]["full_name"] == expected,
            "unexpected Actions repository")
    prs = [row for row in run["pull_requests"] if row["number"] == policy["expected_pr"]]
    require(len(prs) == 1, "expected associated pull request absent or ambiguous")
    pr = prs[0]
    repo_id = run["repository"]["id"]
    require(repo_id == run["head_repository"]["id"] == pr["head"]["repo"]["id"] == pr["base"]["repo"]["id"]
            and run["head_branch"] == pr["head"]["ref"] and pr["base"]["ref"] == "main",
            "unexpected pull request repository or branch")
    candidates = jobs["jobs"]
    require(jobs["total_count"] == len(candidates) <= 1, "unexpected Actions job roster")
    if not candidates:
        return None, {}
    (job,) = candidates
    require(job["name"] == EXPECTED_JOB and job["run_id"] == run["id"]
            and job["head_sha"] == expected_head and job["run_attempt"] == run["run_attempt"]
            and policy["expected_runner"] in job["labels"], "unexpected Actions job identity")
    if job.get("runner_name"):
        require(job["runner_group_name"] == "GitHub Actions"
                and job["runner_name"].startswith("GitHub Actions "), "unexpected hosted runner labels")
    selected = [row for row in job["steps"] if row["name"] in STEPS]
    require([row["name"] for row in selected] == list(STEPS[:len(selected)])
            and all(a["number"] < b["number"] for a, b in zip(selected, selected[1:])),
            "unexpected Actions step roster or order")
    return job, {row["name"]: row["conclusion"] for row in selected}


def elapsed(row):
    start = row.get("started_at")
    finish = row.get("completed_at")
    if start is None or finish is None:
        return None
    seconds = (datetime.fromisoformat(finish) - datetime.fromisoformat(start)).total_seconds()
    require(seconds >= 0 and seconds.is_integer(), "invalid Actions timestamp pair")
    return int(seconds)


def archive_members(policy, run, artifact, path):
    expected_name = f"rt38-isabelle-smoke-{policy['expected_attempt']}"
    related = artifact["workflow_run"]
    require(artifact["name"] == expected_name and related["id"] == run["id"]
            and related["head_sha"] == run["head_sha"] and related["head_branch"] == run["head_branch"]
            and related["repository_id"] == related["head_repository_id"] == run["repository"]["id"],
            "unexpected artifact identity")
    if path is None:
        return {}, {"id": artifact["id"], "status": "expired" if artifact["expired"] else "bytes_unavailable"}
    require(path.stat().st_size == artifact["size_in_bytes"] <= MAX_BYTES, "unexpected artifact size")
    data = path.read_bytes()
    require(artifact["digest"] == f"sha256:{sha(data)}", "artifact digest mismatch")
    with ZipFile(io.BytesIO(data)) as archive:
        infos = archive.infolist()
        names = [item.filename for item in infos]
        require(len(names) == len(set(names)) and set(names) <= REQUIRED_FILES and "host.log" in names,
                "unexpected or duplicate archive member")
        require(sum(item.file_size for item in infos) <= MAX_BYTES, "expanded receipt exceeds the analysis bound")
        contents = {}
        for item in infos:
            mode = item.external_attr >> 16
            require(item.orig_filename == item.filename and not item.is_dir()
                    and (item.create_system != 3 or stat.S_IFMT(mode) in (0, stat.S_IFREG)),
                    "unsafe archive member metadata")
            contents[item.filename] = archive.read(item)
    return contents, {
        "id": artifact["id"], "status": "digest_verified", "zip_sha256": artifact["digest"],
        "zip_bytes": len(data), "members": {name: {"sha256": sha(raw), "bytes": len(raw)}
                                          for name, raw in sorted(contents.items())},
    }


def disk_prefix(lines):
    result = []
    for row in lines:
        if not row.startswith("space path="):
            break
        match = re.fullmatch(r"space path=(/.+) available_bytes=([0-9]+) required_bytes=([0-9]+)", row)
        require(match is not None, "invalid disk sample")
        path, available, required = match.groups()
        result.append({"path": path, "available_bytes": int(available), "required_bytes": int(required)})
    return result


def guard_status(rows, phase, first=None):
    if not rows:
        return "unobserved"
    require(len(rows) <= 3, "too many samples for one disk guard")
    if first:
        require(rows[0]["path"] == first, "post-pull sample uses another Docker root")
    require(len({row["path"] for row in rows}) == len(rows), "duplicate disk path in phase")
    threshold = PULL_MIN if phase == "pre" else RUN_MIN
    for offset, row in enumerate(rows):
        name = row["path"]
        receipt = PurePosixPath(name).name == "rt38-isabelle-smoke"
        expected = RUN_MIN if receipt else threshold
        require(row["required_bytes"] == expected, "unexpected disk threshold")
        require((offset == 0 and not receipt) or (offset > 0 and receipt and offset == len(rows) - 1)
                or (offset == 1 and name == "/var/lib/containerd"),
                "invalid phase disk order")
        if row["available_bytes"] < expected:
            require(offset == len(rows) - 1, "disk guard continued past a failing sample")
            return "threshold_refused"
    complete = len(rows) >= 2 and PurePosixPath(rows[-1]["path"]).name == "rt38-isabelle-smoke"
    return "checked" if complete else "incomplete"


def read_image(policy, raw, pull_output):
    if raw is None:
        return {"status": "unobserved"}
    (image,) = json_data(raw)
    config = image["Config"]
    require(image["Id"] == policy["expected_config"] and image["Os"] == "linux"
            and image["Architecture"] == "amd64" and config["User"] == "isabelle"
            and config["Entrypoint"] == ["Isabelle/bin/isabelle"],
            "image inspection disagrees with selected config, platform, user or entry point")
    require(not SHORTCUTS.intersection(entry.split("=", 1)[0] for entry in config["Env"]),
            "image config contains a shortcut environment variable")
    expected = policy["expected_manifest"]
    pulled = re.findall(r"(?m)^Digest: (sha256:[0-9a-f]{64})\s*$", pull_output)
    require(all(item == expected for item in pulled), "unexpected manifest in docker pull")
    claims = image.get("RepoDigests") or []
    matches = {f"{name}@{expected}" for name in (
        "makarius/isabelle", "docker.io/makarius/isabelle", "index.docker.io/makarius/isabelle",
    )}
    observed = bool(pulled or matches.intersection(claims))
    return {"status": "checked" if observed else "config_only", "config": image["Id"],
            "platform": "linux/amd64", "user": image["Config"]["User"],
            "shortcut_environment_entries_in_image": 0,
            "docker_manifest_observed": expected if observed else None}


def field(lines, name):
    found = [(i, line.removeprefix(name + "=")) for i, line in enumerate(lines)
             if line.startswith(name + "=")]
    require(len(found) <= 1, f"duplicate proof field: {name}")
    return found[0] if found else (-1, None)


def read_proof(raw):
    if not raw:
        return {"status": "unobserved"}
    lines = raw.decode().splitlines()
    indexes = [field(lines, key) for key in (
        "isabelle_version", "isabelle_user", "isabelle_user_heaps", "isabelle_system_heaps",
        "effective_skip_proofs", "effective_quick_and_dirty", "valid_session_exit",
        "invalid_session_exit", "qualification",
    )]
    observed_indexes = [index for index, _ in indexes if index >= 0]
    require(observed_indexes == sorted(observed_indexes), "out of order proof markers")
    (version, user, heaps, system, skip, quick, valid, invalid, qualified) = [value for _, value in indexes]
    report = {"status": "partial", "version": version, "effective_skip_proofs": skip,
              "effective_quick_and_dirty": quick, "valid_session_exit": valid, "invalid_session_exit": invalid}
    if version is not None:
        require(version == "Isabelle2025-2", "unexpected Isabelle version")
    if all((user, heaps, system)):
        require(re.fullmatch(r"/tmp/llmlang-isabelle-home\.[A-Za-z0-9]{8}/.+", user)
                and heaps.startswith(user + "/") and system == "/home/isabelle/Isabelle/heaps",
                "unexpected Isabelle heap paths")
        report["heap_paths"] = {"user": user, "user_heaps": heaps, "system_heaps": system}
    strict = (skip, quick) == ("false", "false")
    if skip not in (None, "false") or quick not in (None, "false"):
        require(valid is None and invalid is None and qualified is None, "proof continued with a nonstrict option")
    if valid is not None:
        positive = lines[indexes[5][0] + 1:indexes[6][0]]
        require(strict and "heap_paths" in report and version is not None
                and valid == "0" and 'ISABELLE_BUILD_OPTIONS=""' in positive
                and any(re.fullmatch(r"Finished LLMLang_Smoke_Valid \(.+", line) for line in positive),
                "missing intended positive session completion")
        report["valid_session_checked"] = True
    if invalid is not None:
        require(valid == "0", "negative session without positive control")
        negative = lines[indexes[6][0] + 1:indexes[7][0]]
        diagnostic = False
        for i, line in enumerate(negative):
            if not re.match(r"^\*\*\* Failed to finish proof\b", line):
                continue
            block = [line]
            for continuation in negative[i + 1:]:
                if not continuation.startswith("***"):
                    break
                block.append(continuation)
            diagnostic |= (any("LLMLang_Smoke_Invalid.thy" in row for row in block)
                           and any(re.fullmatch(r"\*\*\* +1\. +False\s*", row) for row in block))
        report["invalid_false_goal_checked"] = invalid == "1" and diagnostic and 'ISABELLE_BUILD_OPTIONS=""' in negative
    if qualified is not None:
        require(qualified == "passed" and indexes[8][0] == len(lines) - 1
                and report.get("invalid_false_goal_checked"), "unsupported proof qualification claim")
        report["status"] = "qualified"
        report["build_options_reported_empty_sessions"] = 2
    return report


def check_transcripts(policy, files):
    body = files["host.log"]
    proof = files.get("proof.log")
    if proof:
        require(body.endswith(proof), "standalone proof log differs from the host transcript")
    host = (body[:-len(proof)] if proof else body).decode().splitlines()
    header = [
        f"revision={policy['baseline']}", "runner_os=Linux runner_arch=X64",
        f"image_manifest={policy['expected_manifest']} image_config={policy['expected_config']}",
    ]
    require(host[:3] == header[:len(host[:3])], "host transcript identity, checkout or architecture mismatch")
    if len(host) < len(header):
        require(not files.keys() - {"host.log"}, "later receipt with missing host identity")
        return {"checkout": policy["baseline"] if host else None,
                "host": "incomplete_identity", "image": {"status": "unobserved"},
                "proof": {"status": "unobserved"}}
    pre = disk_prefix(host[3:])
    post_starts = [i for i, row in enumerate(host[3 + len(pre):], start=3 + len(pre)) if row.startswith("space path=")]
    offset = post_starts[0] if post_starts else len(host)
    post = disk_prefix(host[offset:])
    require(len(post_starts) == len(post), "noncontiguous post-pull disk samples")
    pre_state = guard_status(pre, "pre")
    require(pre_state == "checked" or not (post or files.keys() - {"host.log"}),
            "later receipt without successful pre-pull disk guard")
    post_state = guard_status(post, "post", pre[0]["path"] if pre else None)
    if pre_state == post_state == "checked":
        require(pre[-1]["path"] == post[-1]["path"], "receipt directory changed between disk samples")
    image = read_image(policy, files.get("image-inspect.json"), "\n".join(host[3 + len(pre):offset]))
    require(not post or image["status"] != "unobserved", "post-pull guards without inspection receipt")
    require(not proof or (post_state == "checked" and image["status"] != "unobserved"),
            "proof transcript without checked post-pull guards and inspected config")
    return {"checkout": policy["baseline"], "host_runner": "Linux/X64", "pre_pull_guard": pre_state,
            "post_pull_guard": post_state, "pre_pull_samples": pre, "post_pull_samples": post,
            "docker_root_available_delta_bytes": (pre[0]["available_bytes"] - post[0]["available_bytes"]
                                                  if pre and post else None),
            "image": image, "proof": read_proof(proof)}


def verify(policy, run, jobs, artifact=None, archive=None):
    sources = source_check(policy)
    job, steps = check_run(policy, run, jobs)
    require(artifact is not None or archive is None, "archive without independent Actions metadata")
    files, archive_state = (archive_members(policy, run, artifact, archive) if artifact is not None else
                            ({}, {"status": "unobserved"}))
    require(not files or (job is not None and bool(job.get("runner_name"))
            and steps.get(STEPS[0]) == steps.get(STEPS[1]) == steps.get(STEPS[3]) == "success"),
            "archive without matching checkout, request, runner and upload steps")
    details = check_transcripts(policy, files) if files else None
    done = run["status"] == "completed" and job is not None and job["status"] == "completed"
    complete = (done and run["conclusion"] == job["conclusion"] == "success"
                and all(steps.get(name) == "success" for name in STEPS)
                and all(row["status"] == "completed" for row in job["steps"] if row["name"] in STEPS))
    qualifies = (complete and details and set(files) == REQUIRED_FILES
                 and details["image"]["status"] == "checked" and details["proof"]["status"] == "qualified")
    if complete and details:
        require(qualifies, "successful Actions step disagrees with the bounded proof receipt")
    result = ("qualified_smoke" if qualifies else "partial_receipt" if details else
              "skipped" if steps.get(STEPS[2]) == "skipped" else
              "artifact_unavailable" if done else
              "hosted_job_unobserved" if run["status"] == "completed" else "not_finished")
    return {"run_id": run["id"], "run_status": run["status"], "run_conclusion": run["conclusion"],
            "job_id": job["id"] if job else None, "job_conclusion": job["conclusion"] if job else None,
            "steps": steps, "sources": sources, "archive": archive_state, "observations": details,
            "job_elapsed_seconds": elapsed(job) if job else None,
            "qualification_step_elapsed_seconds": next((elapsed(row) for row in job["steps"]
                                                         if row["name"] == STEPS[2]), None) if job else None,
            "classification": result, "full_x64_refinement_checked": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--provenance", type=Path)
    parser.add_argument("--run", type=Path)
    parser.add_argument("--jobs", type=Path)
    parser.add_argument("--artifact", type=Path)
    parser.add_argument("--archive", type=Path)
    args = parser.parse_args()
    if args.provenance:
        if args.run or args.jobs or args.artifact:
            parser.error("use one normalized provenance file or the separate Actions API documents")
        provenance = json_data(args.provenance.read_bytes())
    else:
        if not (args.run and args.jobs):
            parser.error("provide run and job API documents")
        provenance = {"run": json_data(args.run.read_bytes()), "jobs": json_data(args.jobs.read_bytes()),
                      "artifact": json_data(args.artifact.read_bytes()) if args.artifact else None}
    policy = json_data((HERE / "protocol.json").read_bytes())
    result = verify(policy, provenance["run"], provenance["jobs"], provenance["artifact"], args.archive)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
