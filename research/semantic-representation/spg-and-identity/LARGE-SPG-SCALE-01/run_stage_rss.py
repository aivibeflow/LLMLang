"""Run the serial U135 paired roster with bounded scratch and retained output."""

import argparse
from pathlib import Path
import gzip
import hashlib
import json
import os
import platform
import shutil
import signal
import subprocess
import sys
import tempfile
import time


MIB = 1024 ** 2
REFERENCE = "a5f281104e367bb13d2d644b0a1e0d1b3d683dce"
PROTOCOL = "d8022779e8649387e1790dddb062dd1e2df56d93"
ROSTER = ("library", (100, 1000, 5000)), ("migration", (100, 2000, 5000))
TEST = {"library": "large_spg_scale_surfaces", "migration": "large_spg_migration_scale"}
BASE_ENV = "LLMLANG_LARGE_SPG_"


def file_digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def directory_size(directory):
    total = 0
    for parent, _, names in os.walk(directory):
        for name in names:
            try:
                total += (Path(parent) / name).stat().st_size
            except FileNotFoundError:
                # The measured child can rename or remove a scratch file.
                continue
    return total


def free_space(path):
    return shutil.disk_usage(path).free


def process_result(command, environment, output, scratch, deadline):
    with output.open("xb") as log:
        with subprocess.Popen(command, env=environment, stdout=log,
                              stderr=subprocess.STDOUT, start_new_session=True) as child:
            stopped = None
            while child.poll() is None:
                if free_space(scratch) < 257 * MIB or directory_size(scratch) >= 127 * MIB:
                    stopped = "disk_budget"
                elif time.monotonic() >= deadline:
                    stopped = "time_budget"
                if stopped:
                    try:
                        os.killpg(child.pid, signal.SIGTERM)
                        child.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        try:
                            os.killpg(child.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                    except ProcessLookupError:
                        pass
                    break
                time.sleep(0.05)
            return {"returncode": child.wait(), "stopped": stopped}


def retain(source, destination, stash):
    if not source.exists():
        return None
    with source.open("rb") as data, destination.open("xb") as storage:
        with gzip.GzipFile(filename="", fileobj=storage, mode="wb", mtime=0) as compressed:
            shutil.copyfileobj(data, compressed)
    if directory_size(stash) > 32 * MIB:
        raise RuntimeError(f"retained data exceeded 32 MiB in {stash}")
    return {"file": destination.relative_to(stash).as_posix(), "sha256": file_digest(destination)}


def result_record(path):
    records = path.read_text().splitlines()
    if len(records) != 1:
        raise ValueError(f"{path} must contain one record")
    return json.loads(records[0])


def audit_record(path):
    prefix = "U135 package audit "
    records = [line.removeprefix(prefix) for line in path.read_text().splitlines()
               if line.startswith(prefix)]
    if len(records) != 1:
        raise ValueError(f"{path} must contain one package audit")
    return json.loads(records[0])


def summarize_attempt(args, record, paths, environment, scratch, deadline):
    if record["fixture"] != {"returncode": 0, "stopped": None}:
        return
    audit = [str(args.audit), "--ignored", "--exact", "audit_saved_package", "--nocapture",
             "--test-threads=1"]
    record["audit_command"] = audit
    record["audit_result"] = process_result(audit, environment, paths["audit.log"], scratch, deadline)
    if record["audit_result"] != {"returncode": 0, "stopped": None}:
        return
    record["timings"] = result_record(paths["timings.jsonl"])
    record["package"] = audit_record(paths["audit.log"])
    timings = record["timings"]
    assert (timings["suite"], timings["n"], timings["seed"], timings["revision"]) == (
        record["suite"], record["n"], 0, REFERENCE,
    ), timings
    if record["suite"] == "migration" and timings["converted_version_hash"] != record["package"]["version_hash"]:
        record["invalid"] = "migration result differs from saved package"
    if record["arm"] == "instrumented":
        check = [sys.executable, str(args.checker), "--suite", record["suite"],
                 "--markers", str(paths["markers.jsonl"]), "--samples", str(paths["samples.jsonl"])]
        record["check_command"] = check
        record["check_result"] = process_result(check, environment, paths["checked.json"], scratch, deadline)
        if record["check_result"] == {"returncode": 0, "stopped": None}:
            record["checked"] = json.loads(paths["checked.json"].read_text())
    elif paths["markers.jsonl"].exists() or "marker_overhead_ns" in timings:
        record["invalid"] = "control unexpectedly recorded instrumentation"


def workload(args, suite, size, round_number, arm, campaign_deadline):
    label = f"round-{round_number}-{suite}-{size}-{arm}"
    out = args.out / label
    out.mkdir()
    with tempfile.TemporaryDirectory(prefix="stage-rss-", dir=args.scratch) as temporary:
        scratch = Path(temporary)
        paths = {name: scratch / name for name in (
            "timings.jsonl", "markers.jsonl", "samples.jsonl", "fixture.log", "audit.log", "checked.json", "package",
        )}
        environment = {name: value for name, value in os.environ.items() if not name.startswith(BASE_ENV)}
        environment.update({
            "TMPDIR": str(scratch),
            BASE_ENV + "N": str(size), BASE_ENV + "SEED": "0", BASE_ENV + "SUITE": suite,
            BASE_ENV + "REVISION": REFERENCE, BASE_ENV + "RESULTS": str(paths["timings.jsonl"]),
            BASE_ENV + "AUDIT_PACKAGE": str(paths["package"]),
        })
        command = [str(getattr(args, suite)), "--ignored", "--exact", TEST[suite], "--test-threads=1"]
        if arm == "instrumented":
            helper_options = ["--helper-period-ms", "10"] if suite == "migration" else []
            command = [sys.executable, str(args.observer), "--parent-period-ms", "2", *helper_options,
                       "--markers", str(paths["markers.jsonl"]), "--samples", str(paths["samples.jsonl"]),
                       "--", *command]
        deadline = min(campaign_deadline, time.monotonic() + 180)
        observed = process_result(command, environment, paths["fixture.log"], scratch, deadline)
        record = {"suite": suite, "n": size, "round": round_number, "arm": arm,
                  "command": command, "fixture": observed}
        try:
            summarize_attempt(args, record, paths, environment, scratch, deadline)
        except (OSError, ValueError, KeyError, AssertionError) as error:
            record["invalid"] = str(error)
        record["files"] = {name: retain(path, out / f"{name}.gz", args.out)
                           for name, path in paths.items() if name != "package"}
        return record


def tools_and_machine(args):
    versions = (("rustc", "--version"), ("cargo", "--version"),
                (os.environ["BOOGIE"], "/version"), (os.environ["Z3"], "--version"))
    tools = {}
    for cmd in versions:
        output = subprocess.check_output(cmd, text=True, stderr=subprocess.STDOUT).strip()
        executable = Path(shutil.which(cmd[0])).resolve(strict=True)
        tools[Path(cmd[0]).name] = {"path": str(executable), "sha256": file_digest(executable), "version": output}
    limit = Path("/sys/fs/cgroup/memory.max")
    cpu = next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")), None)
    return {"platform": platform.uname()._asdict(), "cpu_model": cpu,
            "cpu_affinity": sorted(os.sched_getaffinity(0)),
            "page_size_bytes": os.sysconf("SC_PAGE_SIZE"), "python": sys.version,
            "memory_limit_bytes": limit.read_text().strip() if limit.exists() else None,
            "executables": {name: file_digest(getattr(args, name)) for name in ("library", "migration", "audit")},
            "tools": tools}


def append(path, record):
    with path.open("a", encoding="utf-8") as log:
        log.write(json.dumps(record, sort_keys=True) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("library", "migration", "audit", "observer", "checker", "scratch", "out", "controls"):
        parser.add_argument(f"--{name}", required=True, type=lambda name: Path(name).resolve())
    parser.add_argument("--harness-revision", required=True)
    args = parser.parse_args()
    subprocess.run(["git", "merge-base", "--is-ancestor", PROTOCOL, args.harness_revision], check=True)
    controls = subprocess.check_output([sys.executable, str(args.checker), "--controls", str(args.controls)], text=True)
    if json.loads(controls).get("pass") is not True:
        raise RuntimeError("U135 observer controls failed")
    args.out.mkdir()
    retain(args.controls, args.out / "controls.json.gz", args.out)
    (args.out / "checked-controls.json").write_text(controls)
    journal = args.out / "campaign.jsonl"
    append(journal, {"protocol_revision": PROTOCOL, "implementation_revision": REFERENCE,
                     "harness_revision": args.harness_revision, "machine": tools_and_machine(args),
                     "controls_sha256": file_digest(args.controls)})
    deadline = time.monotonic() + 30 * 60
    for round_number in range(1, 4):
        arms = ("control", "instrumented") if round_number == 2 else ("instrumented", "control")
        for suite, sizes in ROSTER:
            for size in sizes:
                pair = []
                for arm in arms:
                    if time.monotonic() >= deadline or min(free_space(args.out), free_space(args.scratch)) < 256 * MIB:
                        append(journal, {"stopped": "campaign_budget", "round": round_number,
                                         "suite": suite, "n": size, "arm": arm})
                        return
                    record = workload(args, suite, size, round_number, arm, deadline)
                    append(journal, record)
                    pair.append(record)
                valid = all("invalid" not in record and "timings" in record and "package" in record for record in pair)
                match = valid and pair[0]["package"] == pair[1]["package"]
                sampled = next(record for record in pair if record["arm"] == "instrumented")
                control = next(record for record in pair if record["arm"] == "control")
                matching_stages = False
                if match and "checked" in sampled:
                    checked = {stage["stage"] for stage in sampled["checked"]["parent"]["stages"]}
                    original = checked - ({"authoring_commit"} if suite == "migration" else set())
                    matching_stages = checked == sampled["timings"]["stages_ns"].keys() and original == control["timings"]["stages_ns"].keys()
                append(journal, {"pair_package_match": match, "pair_stage_match": matching_stages,
                                 "round": round_number, "suite": suite, "n": size})


if __name__ == "__main__":
    main()
