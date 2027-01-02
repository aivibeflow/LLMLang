"""Repeat a fixed matrix of passive Bochs AP-startup observations."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic

import pexpect

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTO = json.loads((HERE / "protocol.json").read_bytes())
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
OBSERVER = RT / "PC99-APIC-OBSERVER-01"


def sha(raw):
    """Identify the exact consumed bytes."""
    return sha256(raw).hexdigest()


def observe(args, iso, job, root, tools, common):
    """Use logs only; the observing process never sends an emulator input command."""
    subject, quantum, ips, repetition = job
    work = root / f"{subject}-{quantum}-{ips}-{repetition}"
    work.mkdir()
    cfg = work / "pc99.bochsrc"
    template = common["configuration"](tools["bios"], tools["vga"], iso, work)
    source_line = "count=1, ips=80000000,"
    assert template.count(source_line) == 1
    template = template.replace(source_line, f"count=2, ips={ips}, quantum={quantum},")
    cfg.write_text(template)
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    marks = PROTO["bounds"]
    deadline = monotonic() + marks["wall_limit_seconds"]
    sipi_time = None
    terminal = "wall-timeout"
    log_path = work / "bochs.log"

    def log():
        """Read the available log without affecting guest execution."""
        return log_path.read_text(errors="replace") if log_path.exists() else ""

    captured_console = ""
    with pexpect.spawn(str(tools["emulator"]), ["-q", "-f", str(cfg)], cwd=work, env=env,
                       encoding="utf-8", codec_errors="replace", echo=False) as session:
        while monotonic() < deadline:
            try:
                captured_console = (captured_console + session.read_nonblocking(65536, timeout=0.25))[-3000:]
            except pexpect.TIMEOUT:
                pass
            except pexpect.EOF:
                terminal = "emulator-exit"
                break
            if sipi_time is None and log().count("Deliver Start Up IPI") >= 2:
                sipi_time = monotonic()
            if sipi_time is not None and monotonic() - sipi_time >= marks["post_kernel_sipi_seconds"]:
                terminal = "post-sipi-window"
                break
    log_lines = log().splitlines()
    selected = [line for line in log_lines if re.search(
        r"SMP support: yes, quantum=|Deliver (?:INIT|Start Up) IPI|CPU 1 started up|Halting until SIPI|cpu software reset",
        line)]
    assert any(f"SMP support: yes, quantum={quantum}" in line for line in selected), captured_console
    serial_path = work / "serial.log"
    serial = serial_path.read_text(errors="replace") if serial_path.exists() else ""
    serial = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", serial).replace("\x00", "")
    return {"subject": subject, "quantum": quantum, "ips": ips, "repetition": repetition,
            "iso_sha256": PROTO["subjects"][subject]["iso_sha256"],
            "cpu_line": next(line for line in template.splitlines() if line.startswith("cpu:")),
            "cpu_flags": ["-q", "-f"], "terminal": terminal,
            "serial": [line for line in serial.splitlines() if line],
            "startup_log": selected}


def main():
    """Verify exact ISO and runtime tool bytes, then retain each raw process observation."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("combined", "smp_affinity_keep", "grub_tools", "bochs_tools", "scratch"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    assert all(sha((RT / path).read_bytes()) == digest for path, digest in PROTO["inputs"].items())
    old = runpy.run_path(str(OBSERVER / "check.py"))
    tools, tool_hashes = old["bind_tools"](args)
    common = runpy.run_path(str(BOOT / "check.py"))
    images = {"combined": args.combined, "smp-affinity-keep": args.smp_affinity_keep}
    subjects = PROTO["subjects"]
    for subject, path in images.items():
        expected = subjects[subject]
        assert sha(path.read_bytes()) == expected["iso_sha256"]
        for file, receipt in (("kernel.elf", "kernel_sha256"), ("probe.elf", "module_sha256")):
            extracted = subprocess.check_output([tools["isoinfo"], "-R", "-i", path, "-x", f"/boot/{file}"])
            assert sha(extracted) == expected[receipt]
    jobs = [(name, q, rate, trial) for trial in range(PROTO["bounds"]["repetitions_per_cell"])
            for name, spec in subjects.items() for q in spec["quantums"] for rate in spec["ips"]]
    with TemporaryDirectory(prefix="rt38-passive-quantum-", dir=args.scratch) as directory:
        root = Path(directory)
        with ThreadPoolExecutor(max_workers=PROTO["bounds"]["max_parallel_emulators"]) as pool:
            submissions = [pool.submit(observe, args, images[job[0]], job, root, tools, common) for job in jobs]
            results = [future.result() for future in submissions]
    assert all(sha(path.read_bytes()) == subjects[name]["iso_sha256"] for name, path in images.items())
    record = {"protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "tools": tool_hashes,
              "verified_subjects": subjects, "runs": results}
    args.raw.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
