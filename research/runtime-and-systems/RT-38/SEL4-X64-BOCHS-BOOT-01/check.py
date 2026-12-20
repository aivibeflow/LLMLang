"""Replay exact PC99 boot on Bochs with PCID enabled and an inert user breakpoint."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
from shlex import join
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "0a025ddfab7f58bf9b57ec02647e3119d642b0e5"
RT = HERE.parent
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
PROBE = 0x40000A
MARKER = 0x4C4C4D4C50433939


def sha(data):
    """Identify files by the bytes actually consumed by the experiment."""
    return sha256(data).hexdigest()


def exact(path):
    """Reject a local artifact mismatch before replaying the pinned study."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def configuration(bios, vga, iso, root):
    """Use an isolated one-core ISA interpreter with local serial output and a boot CD."""
    return f"""config_interface: textconfig
display_library: term
megs: 256
romimage: file="{bios}"
vgaromimage: file="{vga}"
ata0-master: type=cdrom, path="{iso}", status=inserted
boot: cdrom
cpu: model=corei7_haswell_4770, count=1, ips=80000000, reset_on_triple_fault=0
clock: sync=none
pci: enabled=1, chipset=i440fx
com1: enabled=1, mode=file, dev="{root / 'serial.log'}"
log: "{root / 'bochs.log'}"
panic: action=fatal
error: action=report
info: action=report
mouse: enabled=0
"""


def examine(text):
    """Check the exact user breakpoint, marker, segment privilege and control-register flags."""
    found = re.search(r"^\(0\) Breakpoint 1, (0x[0-9a-f]+) in", text, re.MULTILINE)
    assert found and int(found[1], 16) == PROBE, text[-4000:]
    trace = text[found.start():].strip()

    def value(pattern):
        """Read one complete register value in the stable debugger display format."""
        match = re.search(pattern, trace, re.MULTILINE)
        assert match, pattern
        return int(match[1].replace("_", ""), 16)

    registers = {
        "rip": value(r"^rip: ([0-9a-f_]+)$"),
        "r15": value(r"^r15: ([0-9a-f_]+)$"),
        "cs": value(r"^cs:0x([0-9a-f]+),"),
        "cs_access": value(r"^cs:0x[0-9a-f]+, dh=0x([0-9a-f]+),"),
        "cr0": value(r"^CR0=0x([0-9a-f]+)"),
        "cr3": value(r"^CR3=0x([0-9a-f]+)"),
        "cr4": value(r"^CR4=0x([0-9a-f]+)"),
        "efer": value(r"^EFER=0x([0-9a-f]+)"),
    }
    assert registers["rip"] == PROBE and registers["r15"] == MARKER
    assert registers["cs"] & 3 == 3 and (registers["cs_access"] >> 13) & 3 == 3
    assert registers["cr0"] & (1 << 31) and registers["cr4"] & (1 << 5)
    assert registers["cr4"] & (1 << 17) and registers["cr3"] & 0xFFF == 1
    assert registers["efer"] & (1 << 10)
    stopped, = re.findall(r"^\(0\) \[(0x[0-9a-f]+)\] 002b:0*40000a .*pause +; f390$", trace, re.MULTILINE)
    physical = int(stopped, 16)
    assert physical & 0xFFF == PROBE & 0xFFF
    walk = re.search(r"^linear page (0x[0-9a-f]+) maps to physical page (0x[0-9a-f]+)$", trace, re.MULTILINE)
    assert walk and int(walk[1], 16) == PROBE & ~0xFFF and int(walk[2], 16) == physical & ~0xFFF
    null_unmapped = "physical address not available for linear 0x0000000000000000" in trace
    assert null_unmapped
    leaf_pte = value(r"^\s+PTE: 0x([0-9a-f]+)\s+.* U W P$")
    assert leaf_pte & 7 == 7 and leaf_pte >> 63 == 0
    return {"registers": registers, "ring": registers["cs"] & 3, "probe_physical_address": physical,
            "pcid": registers["cr3"] & 0xFFF, "page_walk": {"linear_page": int(walk[1], 16),
            "physical_page": int(walk[2], 16), "leaf_pte": leaf_pte, "null_page_unmapped": null_unmapped}}, trace.splitlines()


def simulate(tools, bochs, root, iso):
    """Run the guest through a pseudoterminal to its debugger-controlled endpoint."""
    rc = root / "observe.rc"
    rc.write_text(f"lbreak {PROBE:#x}\nc\nr\ncreg\nsreg\npage {PROBE:#x}\npage 0\nq\n")
    cfg = root / "pc99.bochsrc"
    cfg.write_text(configuration(tools["bios"], tools["vga"], iso, root))
    args = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(bochs / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    proc = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(args), "/dev/null"],
                          cwd=root, env=env, input="", text=True, capture_output=True, timeout=85)
    assert proc.returncode == 0 and not proc.stderr, (proc.returncode, proc.stdout[-3500:], proc.stderr)
    checked, trace = examine(proc.stdout)
    serial = (root / "serial.log").read_text()
    serial = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", serial).replace("\x00", "")
    assert "Loading pinned source boot fixture" in serial and "Loader returned" not in serial
    assert "not supported by the processor" not in serial
    log = (root / "bochs.log").read_text().splitlines()
    log_fields = {line.split("]", 1)[-1].strip() for line in log}
    assert {"pcid", "invpcid"} <= log_fields
    return checked, {"serial": [line for line in serial.splitlines() if line],
                     "debugger_breakpoint_and_registers": trace,
                     "selected_cpu_log": [line for line in log if "PCID" in line.upper()]}


def main():
    """Rebuild both exact images and document their separate successful ISA runs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    build_driver, grub_driver = BUILD / "check.py", GRUB / "check.py"
    pinned = [build_driver, grub_driver, BUILD / "evidence.json", GRUB / "evidence.json",
              *(GRUB / name for name in ("early.cfg", "probe.S", "probe.ld"))]
    inputs = {str(path.relative_to(ROOT)): sha(exact(path)) for path in pinned}
    build, boot = (runpy.run_path(str(driver)) for driver in (build_driver, grub_driver))
    prior_build = json.loads((BUILD / "evidence.json").read_bytes())
    prior_boot = json.loads((GRUB / "evidence.json").read_bytes())
    compiler, env, versions = build["tools"](args.build_tools)
    assert versions == prior_build["tools"]
    grub_tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    grub_tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools = {"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
             "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
             "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"}
    package_files = [*tools.values(), *grub_tools.values(),
                     *sorted((args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("*.so.0.0.0"))]
    tool_hashes = {path.name: sha(path.read_bytes()) for path in package_files}
    assert all(tool_hashes[path.name] == prior_boot["tools_sha256"][name] for name, path in grub_tools.items())
    results, raw = {}, {}
    with TemporaryDirectory(prefix="llmlang-bochs-pc99-") as scratch:
        root = Path(scratch)
        source, files = build["checked_source"](args.archive, args.tree, root)
        for profile in ("upstream-default", "fastpath-disabled"):
            record = build["build"](source, profile, root, compiler, env)
            assert record == prior_build["profiles"][profile]
            built = root / f"build-{profile}"
            kernel = root / f"{profile}.elf"
            shutil.copyfile(built / "kernel.elf", kernel)
            shutil.rmtree(built)
            media_root = root / profile
            media_root.mkdir()
            iso, media = boot["make_iso"](args.grub_tools, grub_tools, media_root, kernel, True)
            assert media["kernel_sha256"] == record["elf_sha256"]
            checked, trace = simulate(tools, args.bochs_tools, media_root, iso)
            results[profile] = {"kernel_elf": record["elf_sha256"], "media": media, **checked}
            raw[profile] = trace
            shutil.rmtree(media_root)
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "checked_upstream_source_files": files,
                      "inputs": inputs, "tool_artifacts": tool_hashes, "cpu": "corei7_haswell_4770",
                      "memory_mib": 256, "vcpu": 1, "probe_breakpoint": PROBE, "probe_marker": MARKER,
                      "results": results, "proof_sessions_replayed": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
