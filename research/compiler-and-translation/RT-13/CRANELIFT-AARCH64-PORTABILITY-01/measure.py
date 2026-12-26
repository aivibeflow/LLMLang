"""Check the Cranelift AArch64 guest entry against the shared finite oracle."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

RT = Path("research/compiler-and-translation/RT-13")


def measure(args, work):
    helper = runpy.run_path(str(args.checkout / RT / "MODE-WARM-LOOP-01/run.py"))
    table, _, _, batch_sum, prior = helper["inputs"](args.checkout, work)
    digest = helper["digest"]
    assert "AArch64" in subprocess.check_output(["readelf", "-h", args.executable], text=True)
    lib = args.guest / "usr/lib/aarch64-linux-gnu"
    qemu = args.tools / "qemu-10.0.13/usr/bin/qemu-aarch64"
    loader = lib / "ld-linux-aarch64.so.1"
    launch = [qemu, "-cpu", "max", "-L", args.guest, loader, "--inhibit-cache", "--library-path", lib]
    trace = subprocess.check_output([*launch, "--list", args.executable], text=True)
    libs = {}
    for line in trace.splitlines():
        match = re.search(r"^\s*(\S+) => (\S+)\s", line)
        if match:
            name, path = match.groups()
            full = Path(path)
            assert full.is_relative_to(args.guest) and full.is_file()
            libs[name] = digest(full)
    assert libs["libc.so.6"] == digest(lib / "libc.so.6") and "libLLVM.so.19.1" not in libs
    observations = {}
    for variant, expected in (("reverse", 3), ("reference", 0)):
        p = subprocess.run([*launch, args.executable, variant, table], capture_output=True,
                           text=True, check=False, timeout=90)
        if p.returncode != expected or p.stderr:
            raise RuntimeError((p.returncode, p.stderr, p.stdout[:400]))
        rows = {line.split(maxsplit=1)[0]: line for line in p.stdout.splitlines()}
        key = "mismatch" if variant == "reverse" else "warm"
        assert len(rows) == 3 and rows.keys() == {key, "materialization", "code"}, p.stdout
        verdict, elapsed, assembly = rows[key], rows["materialization"], rows["code"]
        if variant == "reverse":
            assert verdict == "mismatch 3661", (verdict, p.stdout)
            result = {"mismatches": 3661}
        else:
            name, ns, warm, timed = verdict.split()
            assert name == "warm" and (int(warm), int(timed)) == (batch_sum * 500, batch_sum * 1000)
            result = {"warm_ns": int(ns), "warm_checksum": int(warm), "timed_checksum": int(timed)}
        tag, duration = elapsed.split()
        assert tag == "materialization" and assembly.startswith("code ")
        machine = bytes.fromhex(assembly[5:])
        result.update({"materialization_ns": int(duration), "machine_sha256": sha256(machine).hexdigest(),
                       "machine_bytes": len(machine)})
        observations[variant] = result
    return {"target": "aarch64-unknown-linux-gnu", "cases": 4596, "calls": 4596000,
            "fixture_sha256": prior["input_sha256"], "oracle_sha256": prior["reference_sha256"],
            "driver_sha256": digest(args.driver), "elf_sha256": digest(args.executable),
            "guest_dependencies": libs, "loader_sha256": digest(loader), "qemu_sha256": digest(qemu),
            "observations": observations}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "tools", "guest", "executable", "driver"):
        cli.add_argument("--" + name, required=True, type=lambda p: Path(p).resolve())
    args = cli.parse_args()
    with TemporaryDirectory(prefix="clif-oracle-", dir=args.guest.parent) as directory:
        print(json.dumps(measure(args, Path(directory)), sort_keys=True, indent=2))
