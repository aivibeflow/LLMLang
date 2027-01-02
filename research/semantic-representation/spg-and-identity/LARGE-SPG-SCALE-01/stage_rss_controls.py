#!/usr/bin/env python3
"""Synthetic checker cases and opt-in, pipe-coordinated Linux controls."""

import argparse
from contextlib import contextmanager
import json
import mmap
from pathlib import Path
import subprocess
import tempfile
import sys
import time

import check_stage_rss as checker
from observe_stage_rss import file_identity, fingerprint, now, process, sample
from proc_stat_discovery import AMENDMENT, CAPS, Discovery, Process, open_directory

MIB = 1024 * 1024
SIZES = {"earlier": 64, "later": 8, "helper": 48, "pulse": 16}


class Peer:
    def __init__(self, target=False):
        command = [sys.executable, "-B", str(Path(__file__).resolve()), "--worker"]
        if target:
            command.append("--control-target")
        self.child = subprocess.Popen(
            command,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )

    @property
    def pid(self):
        return self.child.pid

    def request(self, *message):
        self.child.stdin.write(json.dumps(message) + "\n")
        self.child.stdin.flush()
        return json.loads(self.child.stdout.readline())

    def close(self):
        if self.child.poll() is None:
            self.child.stdin.close()
            try:
                self.child.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.child.kill()
                self.child.wait()
        self.child.stdout.close()


@contextmanager
def peer(target=False):
    child = Peer(target)
    try:
        yield child
    finally:
        child.close()


def worker():
    mapping = None
    helper = None
    try:
        for line in sys.stdin:
            command, *args = json.loads(line)
            match command:
                case "mark":
                    result = now()
                case "touch":
                    size = args[0] * MIB
                    mapping = mmap.mmap(-1, size, flags=mmap.MAP_PRIVATE | mmap.MAP_ANONYMOUS)
                    for offset in range(0, size, mmap.PAGESIZE):
                        mapping[offset] = 1
                    result = now()
                case "release":
                    mapping.close()
                    mapping = None
                    result = now()
                case "helper_start":
                    helper = Peer(*args)
                    helper.request("mark")
                    result = helper.pid
                case "helper":
                    result = helper.request(*args)
                case "helper_stop":
                    helper.close()
                    helper = None
                    result = now()
                case _:
                    raise ValueError(f"unexpected control command {command}")
            print(json.dumps(result), flush=True)
    finally:
        if mapping:
            mapping.close()
        if helper:
            helper.close()


def live_status(pid):
    """Synchronously read the controlled PID separately from the observer API."""
    before = now()
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            field, rss, unit = line.split()
            if field == "VmRSS:" and unit == "kB":
                return {"pid": pid, "before_ns": before, "after_ns": now(), "rss_kib": int(rss)}
    raise ValueError(f"live RSS absent for controlled PID {pid}")


def measure_controls(data):
    readings = data["readings"]
    markers = data["markers"]
    independent = data["independent"]
    events = data["events"]

    def reading(name, chain, role):
        events_seen = []
        ok = sample(chain, (role, "control", None), events_seen.append)
        if not ok:
            data["failed_read"] = events_seen
            raise ValueError(f"unavailable control reading {name}")
        readings[name] = events_seen[0]

    @contextmanager
    def stage(subject, name):
        start = subject.request("mark")
        yield
        markers.append({"stage": name, "start_ns": start, "end_ns": subject.request("mark")})

    with peer() as subject:
        subject.request("mark")
        root = process(subject.pid)
        for name in ("earlier", "later"):
            with stage(subject, name):
                reading(name + "_baseline", [root], "test")
                events[name + "_touch"] = subject.request("touch", SIZES[name])
                reading(name + "_held", [root], "test")
                events[name + "_release"] = subject.request("release")
        with stage(subject, "helper"):
            pid = subject.request("helper_start")
            child = process(pid)
            reading("parent_baseline", [root], "test")
            reading("helper_baseline", [child, root], "control-helper")
            events["helper_touch"] = subject.request("helper", "touch", SIZES["helper"])
            reading("parent_held", [root], "test")
            reading("helper_held", [child, root], "control-helper")
            independent["helper"] = live_status(pid)
            events["helper_release"] = subject.request("helper", "release")
            subject.request("helper_stop")
        with stage(subject, "pulse"):
            reading("pulse_before", [root], "test")
            events["pulse_touch"] = subject.request("touch", SIZES["pulse"])
            independent["pulse"] = live_status(subject.pid)
            events["pulse_release"] = subject.request("release")
            reading("pulse_after", [root], "test")


def discovery_controls():
    """Collect with the discovery scanner, keeping the off-tree decoy private."""
    from dataclasses import asdict

    executable = fingerprint(sys.executable)
    role = {"role": "control-helper", "role_match": "executable", "exe": executable["file_identity"]}
    script = bytes(Path(__file__).resolve())

    def identify(fd):
        directory = Path("/proc/self/fd") / str(fd)
        if file_identity((directory / "exe").stat()) != executable["file_identity"]:
            return None
        args = (directory / "cmdline").read_bytes().rstrip(b"\0").split(b"\0")
        return role if args[1:] == [b"-B", script, b"--worker", b"--control-target"] else None

    result = {"mode": "proc-stat", "revision": AMENDMENT, "caps": CAPS,
              "role": role, "baseline": [], "held": []}
    with peer() as subject, peer(target=True) as decoy:
        subject.request("mark")
        decoy.request("mark")
        intermediate_pid = subject.request("helper_start")
        leaf_pid = subject.request("helper", "helper_start", True)
        root, middle, leaf = map(process, (subject.pid, intermediate_pid, leaf_pid))
        result["root"], result["middle"], result["leaf"] = map(asdict, (root, middle, leaf))
        result["start_ns"] = subject.request("mark")

        def sample_parent():
            readings = []
            if not sample([root], ("test", "direct-child", executable["file_identity"]), readings.append):
                raise ValueError("control parent RSS unavailable")
            return readings[0]

        with Discovery(Path("/proc"), root, now) as discovery:
            def passes():
                batches = []
                due = now()
                while len(batches) < 3:
                    time.sleep(max(0, due - now()) / 1_000_000_000)
                    sweep, readings = discovery.scan(identify)
                    if any(decoy.pid in [item["pid"] for item in [reading["process"], *reading["ancestry"]]]
                           for reading in readings):
                        raise ValueError("discovery retained the off-tree control")
                    batches.append({"deadline_ns": due, "sweep": sweep, "readings": readings})
                    period = 10_000_000
                    due += (1 + max(0, (now() - due) // period)) * period
                return batches

            with open_directory(Path("/proc") / str(decoy.pid)) as decoy_fd:
                before = process(decoy.pid)
                same_executable = file_identity((Path("/proc/self/fd") / str(decoy_fd) / "exe").stat()) == role["exe"]
                same_role = identify(decoy_fd) == role
                result["parent_baseline"] = sample_parent()
                result["baseline"] = passes()
                result["touch_ns"] = subject.request("helper", "helper", "touch", SIZES["helper"])
                result["parent_held"] = sample_parent()
                result["held"] = passes()
                result["live"] = live_status(leaf_pid)
                result["release_ns"] = subject.request("helper", "helper", "release")
                result["decoy"] = {"same_executable": same_executable, "same_role": same_role,
                                   "outside_test_root": before.parent_pid == root.parent_pid != root.pid,
                                   "alive_through_sweeps": before == process(decoy.pid), "retained": False}
        subject.request("helper", "helper_stop")
        subject.request("helper_stop")
        result["end_ns"] = subject.request("mark")
    result["synthetic_caps"] = synthetic_caps()
    return result


def synthetic_caps():
    """Exercise scanner caps and inaccessible ancestry without reading host processes."""
    def add_stat(namespace, item):
        directory = namespace / str(item.pid)
        directory.mkdir()
        fields = ["S", str(item.parent_pid), *["0"] * 17, str(item.start_ticks)]
        (directory / "stat").write_text(f"{item.pid} (fixture with ) sign) " + " ".join(fields))
        (directory / "status").write_text("VmRSS: 19 kB\n")

    root = Process(11, 10, 9)
    with tempfile.TemporaryDirectory() as raw:
        namespace = Path(raw)
        add_stat(namespace, root)
        for offset in range(CAPS["pids"]):
            add_stat(namespace, Process(1000 + offset, 10, 15))
        with Discovery(namespace, root, lambda: 1) as discovery:
            limit, samples = discovery.scan(lambda _: None)
        if samples or limit["limited"] != "pid_limit":
            raise ValueError("synthetic namespace cap failed")

    with tempfile.TemporaryDirectory() as raw:
        namespace = Path(raw)
        add_stat(namespace, root)
        (namespace / "12").mkdir()  # The required intermediate stat is unavailable.
        add_stat(namespace, Process(13, 12, 11))
        with Discovery(namespace, root, lambda: 1) as discovery:
            missing, samples = discovery.scan(lambda _: None)
        if samples or not missing["omissions"].get("missing_ancestor"):
            raise ValueError("synthetic missing ancestor was attributed")
    return {"namespace_limit": limit, "inaccessible_ancestor": missing}


def synthetic_scanner():
    """Exercise held descriptors and off-tree filtering with a mock proc namespace."""
    root = Process(11, 10, 9)
    middle = Process(12, 11, 10)
    leaf = Process(13, 12, 11)
    decoy = Process(14, 10, 12)
    role = {"role": "control-helper", "role_match": "executable", "exe": [42, 43]}
    checked_pids = set()
    with tempfile.TemporaryDirectory() as raw:
        namespace = Path(raw)
        for item in (root, middle, leaf, decoy):
            directory = namespace / str(item.pid)
            directory.mkdir()
            fields = ["S", str(item.parent_pid), *["0"] * 17, str(item.start_ticks)]
            (directory / "stat").write_text(f"{item.pid} (mock with ) sign) " + " ".join(fields))
            (directory / "status").write_text("VmRSS: 19 kB\n")

        def identify(fd):
            pid = int((Path("/proc/self/fd") / str(fd)).resolve().name)
            checked_pids.add(pid)
            return role if pid in (leaf.pid, decoy.pid) else None

        with Discovery(namespace, root, iter(range(100, 1000)).__next__) as discovery:
            sweep, readings = discovery.scan(identify)
        if checked_pids != {middle.pid, leaf.pid} or len(readings) != 1:
            raise ValueError("synthetic held directory discovery did not exclude the off-tree process")
        checker.check_sweep(sweep, 0, 1000)
        checker.check_discovery_read(readings[0], (root.pid, root.parent_pid, root.start_ticks), sweep, role)
        if readings[0]["rss_kib"] != 19 or readings[0]["process"]["pid"] != leaf.pid:
            raise ValueError("synthetic held-directory RSS result differs")


def synthetic():
    """Exercise the independent logic without collecting process observations."""
    names = tuple(SIZES)
    markers = [{"stage": name, "start_ns": 100 * index, "end_ns": 100 * index + 80}
               for index, name in enumerate(names, start=1)]
    root = {"pid": 11, "parent_pid": 10, "start_ticks": 1}
    child = {"pid": 12, "parent_pid": 11, "start_ticks": 2}

    def read(start, rss, helper=False):
        return {"kind": "reading", "role": "control-helper" if helper else "test",
                "process": child if helper else root, "ancestry": [root] if helper else [],
                "before_ns": start, "after_ns": start + 1, "rss_kib": rss * 1024}
    data = {
        "protocol": checker.PROTOCOL, "page_size": 4096, "sizes_mib": SIZES,
        "markers": markers,
        "readings": {
            "earlier_baseline": read(110, 6), "earlier_held": read(130, 70),
            "later_baseline": read(210, 6), "later_held": read(230, 14),
            "parent_baseline": read(310, 6), "helper_baseline": read(312, 5, True),
            "parent_held": read(330, 6), "helper_held": read(332, 53, True),
            "pulse_before": read(410, 6), "pulse_after": read(450, 6),
        },
        "independent": {
            "helper": {"pid": 12, "before_ns": 340, "after_ns": 341, "rss_kib": 53 * 1024},
            "pulse": {"pid": 11, "before_ns": 430, "after_ns": 431, "rss_kib": 22 * 1024},
        },
        "events": {
            "earlier_touch": 120, "earlier_release": 140, "later_touch": 220, "later_release": 240,
            "helper_touch": 320, "helper_release": 350, "pulse_touch": 420, "pulse_release": 440,
        },
    }
    checker.controls(data)
    # A synthetic witness with a carried peak must fail even if it claims a new stage.
    mutated = data["readings"].copy()
    mutated["later_held"] = mutated["earlier_held"]
    try:
        checker.controls(data | {"readings": mutated})
    except ValueError:
        pass
    else:
        raise AssertionError("accepted a carried sample")
    missed = data["independent"].copy()
    missed["pulse"] = missed["pulse"] | {"rss_kib": 6 * 1024}
    try:
        checker.controls(data | {"independent": missed})
    except ValueError:
        pass
    else:
        raise AssertionError("accepted a pulse with no independent peak")
    executable = {"file_identity": [42, 43]}
    run = {"kind": "run", "protocol": checker.PROTOCOL, "process": root,
           "executable": executable, "parent_period_ns": 2_000_000,
           "helper_period_ns": None, "tools": None}
    done = {"kind": "done", "exit_status": 0, "stopped": None, "at_ns": 900}
    samples = [
        read(110, 6), read(140, 70), read(179, 70), read(230, 14),
    ]
    samples = [item | {"exe": [42, 43], "role_match": "direct-child"} for item in samples]
    report = checker.recompute(markers, [run, *samples, done], names)
    assert report["parent"]["unassigned_reads"] == 1
    assert [row["sample_count"] for row in report["parent"]["stages"]] == [2, 1, 0, 0]
    assert report["parent"]["stages"][0]["maximum_sampled_rss_kib"] == 70 * 1024
    print("Synthetic bracket, carry-over, pulse and missing-coverage cases passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    mode.add_argument("--synthetic", action="store_true")
    mode.add_argument("--collect", action="store_true")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--control-target", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--helper-discovery", choices=("task-children", "proc-stat"),
                        default="task-children")
    args = parser.parse_args()
    if args.worker:
        worker()
    elif args.synthetic:
        synthetic()
        if args.helper_discovery == "proc-stat":
            checker.check_discovery_caps(synthetic_caps())
            synthetic_scanner()
            checker.synthetic_discovery_checks()
            print("Synthetic stat discovery cap, held chain and malformed record cases passed")
    else:
        if args.output is None:
            parser.error("--collect requires a new --output path")
        data = {"protocol": checker.PROTOCOL, "page_size": mmap.PAGESIZE, "sizes_mib": SIZES,
                "markers": [], "readings": {}, "independent": {}, "events": {}}
        with args.output.open("x", encoding="utf-8") as stream:
            try:
                measure_controls(data)
                if args.helper_discovery == "proc-stat":
                    data["helper_discovery"] = discovery_controls()
            finally:
                json.dump(data, stream, indent=2)
                stream.write("\n")


if __name__ == "__main__":
    main()
