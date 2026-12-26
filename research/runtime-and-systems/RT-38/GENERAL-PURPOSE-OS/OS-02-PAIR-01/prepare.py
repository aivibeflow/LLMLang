"""Validate the paired fixture. Only --version invokes QEMU here."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
KERNEL = "images/kernel-x86_64-pc99"
DRIVER = "images/sel4test-driver-image-x86_64-pc99"
QEMU = "usr/bin/qemu-system-x86_64"
BIOS = "usr/share/seabios/bios-256k.bin"


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def linked(elf):
    symbols = subprocess.check_output(["nm", elf], text=True).split()
    for name in ("TEST_DOMAINPAIR0001", "allocman_make_vka", "allocman_utspace_free"):
        require(symbols.count(name) == 1, name)
    for function, expected in {
        "paired": "reserve exercise exercise release_slot vka_utspace_free",
        "reserve": "vka_alloc_untyped vka_cspace_make_path",
        "exercise": "partition partition construct construct retire construct retire retire release_slot release_slot refill",
        "partition": "take_slot vka_untyped_retype",
        "borrower": "seL4_Untyped_Retype seL4_GetMR send_result seL4_X86_Page_GetAddress send_result "
                    "seL4_Recv seL4_X86_Page_GetAddress send_result",
        "construct": "create_helper_process seL4_CapRights_new vka_cnode_copy seL4_Untyped_Retype "
                     "seL4_GetMR start_helper receive receive",
        "retire": "seL4_MessageInfo_new seL4_Send receive wait_for_helper vka_cnode_revoke "
                  "seL4_CNode_Delete cleanup_helper",
        "refill": "take_slot vka_untyped_retype seL4_X86_Page_GetAddress release_slot",
        "release_slot": "vka_cnode_delete vka_cspace_free_path",
    }.items():
        code = subprocess.check_output(["objdump", "-d", "--disassemble=" + function, elf], text=True)
        calls = re.findall(r"\bcall\s+\w+ <([^>]+)>", code)
        ignore = {"receipt", "memset", "_test_abort", "sel4test_get_result"}
        require([c for c in calls if c not in ignore] == expected.split(), (function, calls))


def prepare(bundle, tools):
    pins = json.loads((HERE / "pins.json").read_text())
    for name, digest in pins.items():
        root = tools if name.startswith("usr/") else bundle
        require(hashlib.sha256((root / name).read_bytes()).hexdigest() == digest, name)
    driver = (bundle / DRIVER).read_bytes()
    archive = (bundle / "archive.archive.o.cpio").read_bytes()
    elf = bundle / "sel4test-tests"
    test = elf.read_bytes()
    require(driver.count(archive) == 1 and driver.find(archive) == 560304, DRIVER)
    require(archive.count(test) == 1 and archive.find(test) == 128, "test image")
    require(driver.count(b"^DOMAINPAIR0001$") == 1 and b"^DOMAINVKA0001$" not in driver, "selector")
    linked(elf)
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
