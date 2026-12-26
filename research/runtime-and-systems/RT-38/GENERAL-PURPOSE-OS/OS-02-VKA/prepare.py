"""Verify development artifacts without starting a guest."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from check import elf, require

KERNEL = "images/kernel-x86_64-pc99"
DRIVER = "images/sel4test-driver-image-x86_64-pc99"
ARCHIVE = "archive.archive.o.cpio"
TEST = "sel4test-tests"
QEMU = "usr/bin/qemu-system-x86_64"
BIOS = "usr/share/seabios/bios-256k.bin"


def prepare(bundle, tools):
    pins = json.loads(Path(__file__).with_name("pins.json").read_text())
    for name, digest in pins.items():
        root = tools if name.startswith("usr/") else bundle
        require(hashlib.sha256((root / name).read_bytes()).hexdigest() == digest, name)
    driver = (bundle / DRIVER).read_bytes()
    archive = (bundle / ARCHIVE).read_bytes()
    test = (bundle / TEST).read_bytes()
    require(driver.count(archive) == 1 and driver.find(archive) == 560304, DRIVER)
    require(archive.count(test) == 1 and archive.find(test) == 128, TEST)
    elf(bundle / TEST)
    env = dict(PATH="/usr/bin:/bin", LC_ALL="C",
               LD_LIBRARY_PATH=str(tools / "usr/lib/x86_64-linux-gnu"))
    version = subprocess.check_output([tools / QEMU, "--version"], env=env, text=True)
    require("version 10.0.13 " in version, version)
    argv = [str(tools / QEMU), "-L", str(tools / "usr/share/qemu"),
            "-bios", str(tools / BIOS), "-machine", "pc,accel=tcg", "-smp", "1",
            "-cpu", "Nehalem,-vme,+pdpe1gb,-xsave,-xsaveopt,-xsavec,-fsgsbase,-invpcid,+syscall,+lm,enforce",
            "-m", "3G", "-display", "none", "-vga", "none", "-nic", "none",
            "-monitor", "none", "-serial", "stdio", "-no-reboot",
            "-kernel", str(bundle / KERNEL), "-initrd", str(bundle / DRIVER)]
    return dict(argv=argv, env=env, version=version, pins=pins)


if __name__ == "__main__":
    print(json.dumps(prepare(*(Path(p).resolve() for p in sys.argv[1:])), indent=2))
