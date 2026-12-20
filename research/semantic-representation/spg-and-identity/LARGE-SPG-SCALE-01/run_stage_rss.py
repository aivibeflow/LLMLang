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

sys.dont_write_bytecode = True
from observe_stage_rss import descendants, process
from proc_stat_discovery import AMENDMENT, CAPS
import proof_workload


MIB = 1024 ** 2
REFERENCE = "a5f281104e367bb13d2d644b0a1e0d1b3d683dce"
PROTOCOL = "d8022779e8649387e1790dddb062dd1e2df56d93"
ROSTER = ("library", (100, 1000, 5000)), ("migration", (100, 2000, 5000))
TEST = {"library": "large_spg_scale_surfaces", "migration": "large_spg_migration_scale"}
BASE_ENV = "LLMLANG_LARGE_SPG_"
MIN_FREE = 256 * MIB
LIVE_LIMIT = 128 * MIB
RETAINED_LIMIT = 32 * MIB
JOURNAL_RESERVE = MIB
SUCCESS = {"returncode": 0, "stopped": None}
PROOF_DISCOVERY = {"mode": "proc-stat", "revision": AMENDMENT, "caps": CAPS}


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


class BudgetExceeded(RuntimeError):
    pass


def live_budget(scratch, deadline):
    if free_space(scratch) < MIN_FREE + MIB or directory_size(scratch) >= LIVE_LIMIT - MIB:
        return "disk_budget"
    if time.monotonic() >= deadline:
        return "time_budget"
    return None


def stop_processes(child):
    """Signal captured descendants by identity before stopping the runner."""
    errors = []
    captured = []
    try:
        root = process(child.pid)
        chains = list(descendants(root, errors.append))
        for chain in reversed(chains):
            identity = chain[0]
            try:
                descriptor = os.pidfd_open(identity.pid)
                try:
                    if process(identity.pid) != identity:
                        continue
                    captured.append((identity.pid, descriptor))
                    descriptor = None
                finally:
                    if descriptor is not None:
                        os.close(descriptor)
            except (FileNotFoundError, ProcessLookupError):
                continue
            except OSError as error:
                errors.append({"pid": identity.pid, "errno": error.errno})
    except (FileNotFoundError, ProcessLookupError):
        pass
    except (OSError, ValueError) as error:
        errors.append({"pid": child.pid, "reason": str(error)})

    def send_child(sig):
        for pid, descriptor in captured:
            try:
                signal.pidfd_send_signal(descriptor, sig)
            except ProcessLookupError:
                continue
            except OSError as error:
                errors.append({"pid": pid, "signal": sig.name, "errno": error.errno})

    try:
        send_child(signal.SIGTERM)
        if child.poll() is None:
            child.terminate()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            errors.append({"pid": child.pid, "reason": "runner did not stop after TERM"})
            # The group ID is still bound to this child while it is unreaped.
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait(timeout=5)
        send_child(signal.SIGKILL)
    finally:
        for _, descriptor in captured:
            os.close(descriptor)
    # Discovery can miss a process that exits, spawns, or is reparented.
    return {"captured_descendants": [pid for pid, _ in captured], "errors": errors}


def process_result(command, environment, output, scratch, deadline):
    with output.open("xb") as log:
        before = live_budget(scratch, deadline)
        if before:
            return {"returncode": None, "stopped": before}
        try:
            child = subprocess.Popen(command, env=environment, stdout=log,
                                     stderr=subprocess.STDOUT, start_new_session=True)
        except OSError as error:
            return {"returncode": None, "stopped": "launch_failed", "error": str(error)}
        with child:
            stopped = None
            try:
                while child.poll() is None:
                    stopped = live_budget(scratch, deadline)
                    if stopped:
                        cleanup = stop_processes(child)
                        return {"returncode": child.returncode, "stopped": stopped, "cleanup": cleanup}
                    time.sleep(0.05)
                stopped = live_budget(scratch, deadline)
            except (OSError, KeyboardInterrupt) as error:
                cleanup = stop_processes(child)
                return {"returncode": child.returncode, "stopped": "supervisor_interrupted",
                        "error": str(error), "cleanup": cleanup}
            return {"returncode": child.returncode, "stopped": stopped}


class BoundedOutput:
    def __init__(self, stream, allowance, directory):
        self.stream = stream
        self.allowance = allowance
        self.directory = directory

    def write(self, data):
        if len(data) > self.allowance or free_space(self.directory) - len(data) < MIN_FREE + JOURNAL_RESERVE:
            raise BudgetExceeded("retention lacks space within the registered budget")
        self.allowance -= len(data)
        self.stream.write(data)


def retain(source, destination, stash):
    if not source.exists():
        return None
    allowance = RETAINED_LIMIT - JOURNAL_RESERVE - directory_size(stash)
    try:
        with source.open("rb") as data, destination.open("xb", buffering=0) as storage:
            bounded = BoundedOutput(storage, allowance, stash)
            with gzip.GzipFile(filename="", fileobj=bounded, mode="wb", mtime=0) as compressed:
                shutil.copyfileobj(data, compressed)
    except BudgetExceeded as error:
        destination.unlink(missing_ok=True)
        return {"unavailable": str(error)}
    return {"file": destination.relative_to(stash).as_posix(), "sha256": file_digest(destination)}


def result_record(path):
    records = path.read_text().splitlines()
    if len(records) != 1:
        raise ValueError(f"{path} must contain one record")
    return json.loads(records[0])


def audit_record(output):
    prefix = "U135 package audit "
    lines = [line.removeprefix("test audit_saved_package ... ") for line in output.splitlines()]
    records = [line.removeprefix(prefix) for line in lines if line.startswith(prefix)]
    if len(records) != 1:
        raise ValueError("test output must contain one package audit")
    return json.loads(records[0])


def summarize_attempt(args, record, paths, environment, scratch, deadline):
    if record["fixture"] != SUCCESS:
        return
    audit = [str(args.audit), "--ignored", "--exact", "audit_saved_package", "--nocapture",
             "--test-threads=1"]
    record["audit_command"] = audit
    record["audit_result"] = process_result(audit, environment, paths["audit.log"], scratch, deadline)
    if record["audit_result"] != SUCCESS:
        return
    record["timings"] = result_record(paths["timings.jsonl"])
    record["package"] = audit_record(paths["audit.log"].read_text())
    timings = record["timings"]
    subject = REFERENCE if args.proof is None else args.proof["registration"]["subject_revision"]
    if (timings["suite"], timings["n"], timings["seed"], timings["revision"]) != (
        record["suite"], record["n"], 0, subject,
    ):
        record["invalid"] = "fixture identity differs from the registered suite, size, seed, or revision"
        return
    if record["suite"] == "migration" and timings["converted_version_hash"] != record["package"]["version_hash"]:
        record["invalid"] = "migration result differs from saved package"
    if args.proof is not None:
        proof_workload.ensure_proof(timings, record["package"], paths["mapping.pb"].read_bytes(),
                                    record["n"], args.machine["proof_tools"])
    if record["arm"] == "instrumented":
        if args.proof is not None:
            with paths["samples.jsonl"].open(encoding="utf-8") as samples:
                proof_workload.ensure_observer_run(json.loads(samples.readline()), record["command"],
                                                   args.machine, PROOF_DISCOVERY)
        check = [sys.executable, "-B", str(args.checker), "--suite", record["suite"],
                 "--markers", str(paths["markers.jsonl"]), "--samples", str(paths["samples.jsonl"])]
        record["check_command"] = check
        record["check_result"] = process_result(check, environment, paths["checked.json"], scratch, deadline)
        if record["check_result"] == SUCCESS:
            record["checked"] = json.loads(paths["checked.json"].read_text())
    elif (paths["markers.jsonl"].exists() or "marker_overhead_ns" in timings
          or (args.proof is not None and paths["samples.jsonl"].exists())):
        record["invalid"] = "control unexpectedly recorded instrumentation"


def workload(args, suite, size, round_number, arm, campaign_deadline, journal):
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
        if args.proof is not None:
            paths["mapping.pb"] = scratch / "mapping.pb"
            environment.update({
                BASE_ENV + "WORKLOAD": proof_workload.MODE,
                BASE_ENV + "REVISION": args.proof["registration"]["subject_revision"],
                BASE_ENV + "AUDIT_MAPPING": str(paths["mapping.pb"]),
            })
        command = [str(getattr(args, suite)), "--ignored", "--exact", TEST[suite], "--test-threads=1"]
        if arm == "instrumented":
            helper_options = ["--helper-period-ms", "10"] if suite == "migration" else []
            if args.helper_discovery == "proc-stat":
                helper_options += ["--helper-discovery", "proc-stat"]
            command = [sys.executable, "-B", str(args.observer), "--parent-period-ms", "2", *helper_options,
                       "--markers", str(paths["markers.jsonl"]), "--samples", str(paths["samples.jsonl"]),
                       "--", *command]
        deadline = min(campaign_deadline, time.monotonic() + 180)
        observed = process_result(command, environment, paths["fixture.log"], scratch, deadline)
        record = {"suite": suite, "n": size, "round": round_number, "arm": arm,
                  "command": command, "fixture": observed}
        try:
            summarize_attempt(args, record, paths, environment, scratch, deadline)
        except (OSError, ValueError, TypeError, KeyError, AssertionError) as error:
            record["invalid"] = str(error)
        record["files"] = {}
        for name, path in paths.items():
            if name == "package":
                continue
            try:
                record["files"][name] = retain(path, out / f"{name}.gz", args.out)
            except OSError as error:
                record["files"][name] = {"unavailable": f"could not retain artifact: {error}"}
        if any(item and "unavailable" in item for item in record["files"].values()):
            record["campaign_stop"] = "retention_interrupted"
        elif any(record.get(step, {}).get("stopped") for step in ("fixture", "audit_result", "check_result")):
            record["campaign_stop"] = "attempt_interrupted"
        if not append(journal, record):
            record["campaign_stop"] = "journal_budget"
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
    def encode(value):
        return (json.dumps(value, sort_keys=True) + "\n").encode()

    raw = encode(record)
    available = min(RETAINED_LIMIT - directory_size(path.parent), free_space(path.parent) - MIN_FREE)
    complete = len(raw) + 4096 <= available
    if not complete:
        compact = {name: record[name] for name in
                   ("round", "suite", "n", "arm", "command", "fixture", "files", "invalid")
                   if name in record}
        compact["campaign_stop"] = "journal_budget"
        raw = encode(compact)
        if len(raw) > available:
            raise BudgetExceeded("retained budget exhausted before recording the final status")
    with path.open("ab") as log:
        log.write(raw)
    return complete


def pair_status(sampled, control):
    valid = all("invalid" not in record and "timings" in record and "package" in record
                for record in (sampled, control))
    proof_arms = tuple(record.get("timings", {}).get("workload") for record in (sampled, control))
    if valid and proof_arms == (proof_workload.MODE, proof_workload.MODE):
        match = proof_workload.pair_projection(sampled) == proof_workload.pair_projection(control)
    else:
        match = valid and proof_arms == (None, None) and sampled["package"] == control["package"]
    matching_stages = False
    if match and "checked" in sampled:
        checked = {stage["stage"] for stage in sampled["checked"]["parent"]["stages"]}
        additional = {"authoring_commit"} if sampled["suite"] == "migration" else set()
        matching_stages = checked == sampled["timings"]["stages_ns"].keys() and checked - additional == control["timings"]["stages_ns"].keys()
    return {"pair_package_match": match, "pair_stage_match": matching_stages}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("library", "migration", "audit", "observer", "checker", "scratch", "out", "controls"):
        parser.add_argument(f"--{name}", required=True, type=lambda name: Path(name).resolve())
    parser.add_argument("--harness-revision", required=True)
    parser.add_argument("--suite", choices=("migration",))
    parser.add_argument("--helper-discovery", choices=("task-children", "proc-stat"),
                        default="task-children")
    parser.add_argument("--workload", choices=(proof_workload.MODE,))
    parser.add_argument("--proof-amendment")
    parser.add_argument("--subject-revision")
    args = parser.parse_args()
    args.proof = None
    fallback = args.helper_discovery == "proc-stat"
    if fallback != (args.suite == "migration"):
        parser.error("the registered fallback requires both --suite migration and --helper-discovery proc-stat")
    requested = (args.workload, args.proof_amendment, args.subject_revision)
    if any(requested):
        if not all(requested) or not fallback:
            parser.error("proof mode requires explicit workload, amendment, subject, and migration proc-stat selection")
        args.proof = proof_workload.load_registration(args.proof_amendment, args.subject_revision,
                                                       args.harness_revision, PROTOCOL, AMENDMENT)
        directory = Path(__file__).resolve().parent
        proof_workload.verify_harness(args.harness_revision, {
            name: directory / name for name in ("run_stage_rss.py", "proof_workload.py", "proc_stat_discovery.py")
        } | {"observe_stage_rss.py": args.observer, "check_stage_rss.py": args.checker}, file_digest)
        args.machine = tools_and_machine(args)
        proof_workload.runtime(args.machine, args.proof, file_digest)
    subprocess.run(["git", "merge-base", "--is-ancestor", PROTOCOL, args.harness_revision], check=True)
    if fallback:
        args.harness_revision = subprocess.check_output(
            ["git", "rev-parse", "--verify", args.harness_revision + "^{commit}"], text=True,
        ).strip()
        subprocess.run(["git", "merge-base", "--is-ancestor", AMENDMENT, args.harness_revision], check=True)
        if args.harness_revision == AMENDMENT:
            parser.error("use a separately published observation harness revision")
    controls = subprocess.check_output([sys.executable, "-B", str(args.checker), "--controls", str(args.controls)], text=True)
    checked_controls = json.loads(controls)
    if checked_controls.get("pass") is not True:
        raise RuntimeError("U135 observer controls failed")
    if fallback != (checked_controls.get("helper_discovery", {}).get("revision") == AMENDMENT):
        raise RuntimeError("control discovery mode differs from the campaign")
    args.out.mkdir()
    if "unavailable" in retain(args.controls, args.out / "controls.json.gz", args.out):
        raise BudgetExceeded("could not retain registered control evidence")
    (args.out / "checked-controls.json").write_text(controls)
    journal = args.out / "campaign.jsonl"
    header = {"protocol_revision": PROTOCOL, "implementation_revision": REFERENCE,
              "harness_revision": args.harness_revision,
              "machine": tools_and_machine(args) if args.proof is None else args.machine,
              "campaign_driver_sha256": file_digest(Path(__file__).resolve()),
              "controls_sha256": file_digest(args.controls)}
    roster = ROSTER
    if fallback:
        header["helper_discovery"] = {"mode": "proc-stat", "revision": AMENDMENT}
        roster = tuple(entry for entry in ROSTER if entry[0] == args.suite)
    if args.proof is not None:
        header.update(implementation_revision=args.subject_revision, proof_workload=args.proof, machine=args.machine)
        roster = (("migration", (proof_workload.N,)),)
    if not append(journal, header):
        return
    deadline = time.monotonic() + 30 * 60
    for round_number in range(1, 4):
        arms = ("control", "instrumented") if round_number == 2 else ("instrumented", "control")
        for suite, sizes in roster:
            for size in sizes:
                pair = []
                for arm in arms:
                    if time.monotonic() >= deadline or min(free_space(args.out), free_space(args.scratch)) < MIN_FREE + JOURNAL_RESERVE:
                        append(journal, {"stopped": "campaign_budget", "round": round_number,
                                         "suite": suite, "n": size, "arm": arm})
                        return
                    record = workload(args, suite, size, round_number, arm, deadline, journal)
                    if "campaign_stop" in record:
                        return
                    pair.append(record)
                sampled = next(record for record in pair if record["arm"] == "instrumented")
                control = next(record for record in pair if record["arm"] == "control")
                if not append(journal, {**pair_status(sampled, control),
                                        "round": round_number, "suite": suite, "n": size}):
                    return


if __name__ == "__main__":
    main()
