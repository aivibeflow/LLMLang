"""One preregistered split from a verified strict PC99 CSpec prefix."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import sqlite3
import subprocess
import sys
import time

ROSTER = ("RT38_PC99_Cut", "CBaseRefine", "CRefine")
WITNESS = "RT38_Refinement_Witness"
PLATFORM = "polyml-5.9.2_x86_64_32-linux"
UNSET = (
    "QUICK_AND_DIRTY AINVS_QUICK_AND_DIRTY CREFINE_QUICK_AND_DIRTY "
    "REFINE_QUICK_AND_DIRTY SKIP_AINVS_PROOFS SKIP_DUPLICATED_PROOFS "
    "SKIP_REFINE_PROOFS SORRY_BITFIELD_PROOFS SORRY_MODIFIES_PROOFS "
    "L4V_ARCH_IS_ARM MOO L4V_FEATURES L4V_PLAT INPUT_NUM_DOMAINS CONFIG "
    "TOOLPREFIX CROSS_COMPILER_PREFIX ISABELLE_BUILD_OPTIONS ISABELLE_HOME_USER "
    "ISABELLE_HEAPS ISABELLE_HEAPS_SYSTEM RT38_C_INPUT_DIR"
).split()
SCRIPT = Path(__file__).resolve().parent
PINS = json.loads((SCRIPT / "launch-pins.json").read_text())
CGROUP = Path("/sys/fs/cgroup")


def sha(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def memory_events():
    return dict((key, int(value)) for key, value in
                (line.split() for line in (CGROUP / "memory.events").read_text().splitlines()))


def check_file(path, expected):
    require(path.stat().st_size == expected["size"] and sha(path) == expected["sha256"],
            f"prefix mismatch: {expected['path']}")


class Run:
    def __init__(self, root):
        self.root = root
        self.output = root / "split-01-local" / "trial"
        self.overlay = self.output.parent / "overlay"
        self.next_sample = 0.0
        self.custody = root / "custody-pc99"
        self.user_home = self.output / "user-home"
        self.isabelle = root / "Isabelle/bin/isabelle"
        self.repo = root / "l4v"
        self.c_dir = self.repo / "spec/cspec/c/build/X64"
        self.started = time.monotonic()
        self.deadline = self.started + PINS["limits"]["elapsed_seconds"]
        self.initial_events = memory_events()
        self.env = {key: value for key, value in os.environ.items() if key not in UNSET}
        path = [root / name for name in ("python-venv/bin", "native-tools/usr/bin", "mlton-bin/bin")]
        self.env.update(
            USER_HOME=str(self.user_home), L4V_ARCH="X64", LC_ALL="C.UTF-8", PYTHONUNBUFFERED="1",
            PATH=os.pathsep.join([*(str(p) for p in path), os.environ["PATH"]]),
            LD_LIBRARY_PATH=str(root / "native-tools/usr/lib/x86_64-linux-gnu"),
        )
        self.output.mkdir(mode=0o700)
        self.roster = {target: "unrun" for target in (*ROSTER, WITNESS)}
        self.detail = "initializing"
        self.checkpoint()

    def checkpoint(self):
        status = {"detail": self.detail, "elapsed_seconds": round(time.monotonic()-self.started, 2),
                  "memory_events": memory_events(), "initial_memory_events": self.initial_events,
                  "free_bytes": shutil.disk_usage(self.root).free, "sessions": self.roster}
        path = self.output / "status.tmp"
        path.write_text(json.dumps(status, indent=2) + "\n")
        path.replace(self.output / "status.json")
        now = time.monotonic()
        if now >= self.next_sample:
            self.next_sample = now + 10
            self.sample(status)

    def sample(self, status):
        memory = dict(line.split() for line in (CGROUP / "memory.stat").read_text().splitlines())
        ps = subprocess.check_output(["ps", "-e", "-o", "pid=,ppid=,rss=,comm="],
                                     text=True).splitlines()
        rows = {}
        for line in ps:
            columns = line.split(maxsplit=3)
            if len(columns) == 4:
                pid, ppid, rss = map(int, columns[:3])
                rows[pid] = (ppid, rss, columns[3])
        def own(pid):
            while pid in rows and pid > 1:
                if pid == os.getpid():
                    return True
                parent = rows[pid][0]
                if parent == pid:
                    break
                pid = parent
            return False
        processes = [{"pid": pid, "comm": comm, "rss_bytes": rss * 1024}
                     for pid, (_, rss, comm) in rows.items()
                     if comm in {"java", "poly"} and own(pid)]
        sample = {
            "elapsed_seconds": status["elapsed_seconds"], "detail": status["detail"],
            "cgroup_current_bytes": int((CGROUP / "memory.current").read_text()),
            "cgroup_lifetime_peak_bytes": int((CGROUP / "memory.peak").read_text()),
            "memory_stat": {key: int(memory[key])
                            for key in ("anon", "file", "shmem", "kernel", "pagetables", "slab")
                            if key in memory},
            "memory_events": status["memory_events"], "processes": processes,
        }
        with (self.output / "resources.jsonl").open("a") as stream:
            stream.write(json.dumps(sample, sort_keys=True) + "\n")

    def run(self, label, argv):
        log = self.output / (label + ".log")
        result = {"label": label, "argv": list(map(str, argv))}
        with log.open("xb") as stream:
            require(time.monotonic() < self.deadline - 5, f"budget exhausted before {label}")
            with subprocess.Popen(argv, cwd=self.repo, env=self.env, start_new_session=True,
                                  stdout=stream, stderr=subprocess.STDOUT) as process:
                try:
                    while process.poll() is None:
                        self.checkpoint()
                        if time.monotonic() >= self.deadline - 5:
                            result["interruption"] = "six-hour cumulative time ceiling"
                            break
                        events = memory_events()
                        if any(events[key] > self.initial_events[key]
                               for key in ("oom", "oom_kill")):
                            result["interruption"] = "new cgroup OOM event"
                            break
                        if shutil.disk_usage(self.root).free == 0:
                            result["interruption"] = "workspace full"
                            break
                        time.sleep(min(1, self.deadline - 5 - time.monotonic())
                                   if time.monotonic() < self.deadline - 5 else 0)
                finally:
                    if "interruption" in result or process.poll() is None:
                        try:
                            os.killpg(process.pid, signal.SIGTERM)
                        except ProcessLookupError:
                            pass
                        time.sleep(min(2, max(0, self.deadline - time.monotonic())))
                        try:
                            os.killpg(process.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                result["exit_code"] = process.wait()
        result["log_sha256"] = sha(log)
        result["elapsed_seconds"] = round(time.monotonic()-self.started, 2)
        (self.output / (label + ".json")).write_text(json.dumps(result, indent=2) + "\n")
        require("interruption" not in result, result.get("interruption"))
        require(all(memory_events()[key] == self.initial_events[key] for key in ("oom", "oom_kill")),
                "new cgroup OOM event")
        return result["exit_code"], log.read_text(errors="replace")

    def checked(self, label, argv):
        rc, output = self.run(label, argv)
        require(rc == 0, f"{label} exit {rc}")
        return output.strip()

    def stage_prefix(self):
        paths = {"root": self.root, "l4v": self.repo, "seL4": self.root / "seL4",
                 "isabelle": self.root / "Isabelle", "prefix_user_home": self.root / "replay-home",
                 "new_user_home": self.user_home, "generated_c_dir": self.c_dir}
        require({key: hashlib.sha256(bytes(path)).hexdigest() for key, path in paths.items()}
                == PINS["path_string_sha256"], "original path identity mismatch")
        require(int((CGROUP / "memory.max").read_text()) == PINS["limits"]["memory_max_bytes"]
                and (CGROUP / "cpu.max").read_text().strip() == PINS["limits"]["cpu_max"],
                "worker cgroup limits changed")
        require(not any((self.root / "replay-home/.isabelle/heaps" / PLATFORM / name).exists()
                        for name in ROSTER), "unexpected completed C-stage heap in original home")
        for name in (*ROSTER, WITNESS):
            require(not any((self.root / "Isabelle/heaps" / PLATFORM / path).exists() for path in
                            (name, f"log/{name}.db")), "unexpected C-stage system heap/database")
        self.detail = "verifying the full source/runtime and original prefix manifest"
        self.checkpoint()
        inventory = self.custody / "restore-manifest.jsonl"
        require(sha(inventory) == PINS["inventory_sha256"], "custody manifest mismatch")
        self.checked("custody-inventory", [sys.executable, "-B", self.custody / "manifest.py",
                                           "check", self.root, inventory])
        for relative, expected in PINS["workbench_files"].items():
            require(sha(self.root / relative) == expected, f"workbench mismatch: {relative}")
        layer = self.root / "isabelle-workbench-layer.tar.gz"
        check_file(layer, {**PINS["workbench_layer"], "path": layer.name,
                           "sha256": PINS["workbench_layer"]["digest"].split(":")[1]})
        for row in PINS["system_heaps"]:
            check_file(self.root / row["path"], row)
        checklist = self.custody / "host-tool-pins.sha256"
        require(sha(checklist) == PINS["host_tool_checklist_sha256"], "host checklist mismatch")
        self.checked("host-tools", ["sha256sum", "-c", checklist])
        for key in ("l4v", "seL4"):
            repository = paths[key]
            for field, selector in (("commit", "HEAD"), ("tree", "HEAD^{tree}")):
                actual = self.checked(key + "-" + field,
                                      ["git", "-C", repository, "rev-parse", selector])
                require(actual == PINS["pins"][key][field], f"{key} {field} mismatch")
            self.checked(key + "-tracked-clean", ["git", "-C", repository, "diff", "--quiet", "HEAD"])
        require(sha(self.root / "release-17.0.0.xml") == PINS["release_manifest_sha256"],
                "release manifest mismatch")
        self.check_inputs()
        for relative, expected in PINS["overlay_files"].items():
            require(sha(self.overlay / relative) == expected, f"overlay mismatch: {relative}")
        for row in PINS["prefix_files"]:
            original = self.root / row["path"]
            target = self.user_home / Path(row["path"]).relative_to("replay-home")
            check_file(original, row)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(original, target)
            check_file(target, row)
        for row in PINS["added_prefix"]:
            relative = Path(row["path"])
            original = self.root / "continuation-01-local/user-home" / relative
            target = self.user_home / relative
            check_file(original, row)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(original, target)
            check_file(target, row)
        alias = self.custody / "ckernel-directory.settings"
        require(sha(alias) == PINS["symbolic_settings_sha256"], "alias settings hash mismatch")
        require(alias.read_text() == f'export RT38_C_INPUT_DIR="{self.c_dir}"\n'
                                    "isabelle_directory '$RT38_C_INPUT_DIR'\n",
                "unexpected alias settings")
        settings = self.user_home / ".isabelle/etc/settings"
        original = (self.root / "replay-home/.isabelle/etc/settings").read_bytes()
        with settings.open("ab") as stream:
            stream.write(alias.read_bytes())
        require(settings.read_bytes() == original + alias.read_bytes()
                and sha(settings) == PINS["effective_settings_sha256"],
                "settings delta mismatch")
        for name in ("ROOT", WITNESS + ".thy"):
            destination = self.output / "witness" / name
            destination.parent.mkdir(exist_ok=True)
            shutil.copy2(SCRIPT / "witness" / name, destination)
        self.verify_options()

    def verify_options(self):
        options = {key: self.checked("option-" + key, [self.isabelle, "options", "-b", "-g", key])
                   for key in PINS["strict_options"]}
        require(options == PINS["strict_options"], "effective strict Isabelle options mismatch")
        for key, value in {
            "L4V_ARCH": "X64", "RT38_C_INPUT_DIR": str(self.c_dir), "ML_SYSTEM": "polyml-5.9.2",
            "ML_OPTIONS": "--minheap 500 --maxheap 12200", "ISABELLE_HOME_USER": str(self.user_home / ".isabelle"),
            "ISABELLE_HEAPS": str(self.user_home / ".isabelle/heaps"),
            "ISABELLE_HEAPS_SYSTEM": str(self.root / "Isabelle/heaps"),
            "ISABELLE_TOOL_JAVA_OPTIONS": "-Djava.awt.headless=true -Xms256m -Xmx2g -Xss16m",
        }.items():
            require(self.checked("setting-" + key, [self.isabelle, "getenv", "-b", key]) == value,
                    f"effective setting mismatch: {key}")
        forbidden = [name for name in UNSET if name not in
                     {"RT38_C_INPUT_DIR", "ISABELLE_HOME_USER", "ISABELLE_HEAPS", "ISABELLE_HEAPS_SYSTEM"}]
        require(not self.checked("settings-proof-flags", [self.isabelle, "getenv", "-b", *forbidden]),
                "a proof/config override survived")

    def check_inputs(self):
        for file, label in (("kernel_all.c_pp", "C_input_raw"), ("umm_types.txt", "UMM")):
            path = self.c_dir / file
            require(sha(path) == PINS["inputs"][label + "_sha256"]
                    and path.stat().st_size == PINS["inputs"][label + "_bytes"],
                    f"generated input changed: {file}")

    def stage(self, target):
        self.check_inputs()
        self.detail = target + " dependency-only preflight"
        self.next_sample = 0
        self.checkpoint()
        arguments = ["-d", self.overlay]
        if target == WITNESS:
            arguments += ["-d", self.output / "witness"]
        build = [self.isabelle, "build", "-b", "-v", "-j", "1"]
        rc, output = self.run(target + "-preflight", [*build, "-n", *arguments, target])
        skipped = re.findall(r"^Skipping (\S+) \.\.\.$", output, re.MULTILINE)
        unfinished = re.findall(r"^Unfinished session\(s\): (.+)$", output, re.MULTILINE)
        require(rc == 1 and skipped == [target] and unfinished == [target]
                and "Missing session sources entry" not in output,
                f"unexpected preflight for {target}: exit {rc}; skipping {skipped}; unfinished {unfinished}")
        self.detail = "checking " + target
        self.next_sample = 0
        self.roster[target] = "started, verdict pending"
        self.checkpoint()
        rc, output = self.run(target, [*build, *arguments, target])
        started = re.findall(r"^(?:Building|Running) (\S+)", output, re.MULTILINE)
        require(rc == 0 and started == [target] and re.search(
            rf"^Finished {re.escape(target)} \(", output, re.MULTILINE)
            and "Missing session sources entry" not in output, f"{target} lacks a clean finish (exit {rc})")
        heap_dir = self.user_home / ".isabelle/heaps" / PLATFORM
        heap, db = heap_dir / target, heap_dir / "log" / (target + ".db")
        with sqlite3.connect(db.as_uri() + "?mode=ro&immutable=1", uri=True) as conn:
            row = conn.execute("select return_code, output_heap from isabelle_session_info "
                               "where session_name=?", (target,)).fetchone()
            require(row and row[0] == 0 and row[1] and conn.execute("pragma quick_check").fetchall()
                    == [("ok",)], f"missing successful session database receipt: {target}")
        record = {"heap_sha256": sha(heap), "database_sha256": sha(db), "db_return_code": row[0],
                  "heap_bytes": heap.stat().st_size}
        (self.output / (target + "-receipt.json")).write_text(json.dumps(record, indent=2) + "\n")
        self.roster[target] = "passed"
        self.next_sample = 0
        self.detail = target + " passed"
        self.checkpoint()

    def execute(self):
        self.stage_prefix()
        for target in (*ROSTER, WITNESS):
            self.stage(target)
        self.checked("witness-export", [self.isabelle, "export", "-n", "-d", self.overlay, "-d",
                     self.output / "witness", "-O", self.output / "theorems",
                     "-x", WITNESS + ":rt38/**", WITNESS])
        names = {"Refine.refinement", "Refine_C.refinement2", "Refine_C.seL4_refinement",
                 "Refine_C.true_refinement"}
        exports = {path.stem for path in (self.output / "theorems").rglob("*.txt")}
        require(exports == names, "unexpected theorem export roster")
        self.detail = "C chain finished; four theorem objects exported for separate assessment"
        self.checkpoint()


run = Run(Path(sys.argv[1]).resolve())
try:
    run.execute()
except (RuntimeError, OSError, sqlite3.Error) as error:
    run.detail = str(error)
    run.next_sample = 0
    run.checkpoint()
    raise SystemExit(str(error)) from error
