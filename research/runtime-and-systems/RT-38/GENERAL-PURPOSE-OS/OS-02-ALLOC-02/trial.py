"""One-shot preparation, capture and audit with local evidence on every exit."""

import hashlib
import json
from pathlib import Path
import platform
import resource
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent


def main():
    mode, rev, *paths = sys.argv[1:]
    if not __debug__ or mode not in ("dev", "registered"):
        raise ValueError("mode")
    src, tools, grub, tcg, out = (Path(p).resolve() for p in paths)
    out.mkdir()
    work, guest = out / "work", out / "guest"
    resource.setrlimit(resource.RLIMIT_AS, (3*1024**3, 3*1024**3))
    available = int(next(x.split()[1] for x in open("/proc/meminfo")
                         if x.startswith("MemAvailable:")))*1024
    free = shutil.disk_usage(out).free
    manifest = {p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                for p in sorted(HERE.iterdir()) if p.is_file()}
    pre = dict(mode=mode, revision=rev, free=free, available=available, limit=3*1024**3,
               source=hashlib.sha256(src.read_bytes()).hexdigest(), inputs=manifest,
               python=platform.python_version(), kernel=platform.release())
    (out / "preflight.json").write_text(json.dumps(pre, indent=2))
    if free < 512*1024**2 or available < 3*1024**3:
        raise RuntimeError("insufficient resources")
    if mode == "registered":
        def git(*args):
            return subprocess.check_output(["git", *args], cwd=HERE, text=True).strip()
        assert git("rev-parse", "HEAD") == rev and not git("status", "--porcelain")
        base = json.loads((HERE / "pins.json").read_bytes())["base"]
        assert not git("diff", "--name-only", base, rev, "--", "../OS-02-ALLOC-01",
                       "../../PC99-TWO-READY-QUEUE-01", "../../SEL4-X64-BOOT-QUALIFICATION-01",
                       "../../SEL4-X64-BUILD-SCOPE-01")

    def stage(name, seconds, *args):
        command = ["timeout", str(seconds), "/usr/bin/python3", "-B", name+".py", *map(str, args)]
        with (out/(name+".out")).open("xb") as so, (out/(name+".err")).open("xb") as se:
            start = time.monotonic_ns()
            code = subprocess.run(command, cwd=HERE, stdout=so, stderr=se).returncode
            row = dict(command=command, exit=code, elapsed_ns=time.monotonic_ns()-start)
            with (out / "commands.jsonl").open("a") as log:
                print(json.dumps(row), file=log)
            print(row, flush=True)
        return code

    rc = stage("build", 300, src, tools, work)
    if rc:
        return rc
    rc = stage("observe", 3600 if mode == "registered" else 200, mode, rev, work, grub, tcg, guest)
    if not (guest / "pairs.bin").exists():
        return rc or 1
    audit = stage("audit", 120, mode, rev, guest)
    if rc or audit:
        return rc or audit
    return stage("controls", 300, mode, rev, guest)


if __name__ == "__main__":
    sys.exit(main())
