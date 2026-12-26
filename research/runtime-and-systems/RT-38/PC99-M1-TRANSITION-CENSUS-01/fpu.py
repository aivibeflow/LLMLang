"""Observe ordinary boot XSAVE and XRSTOR on the two exact upstream PC99 ELFs."""

import argparse
import json
from pathlib import Path
import re
import runpy
from shlex import join
import subprocess
from tempfile import TemporaryDirectory

from elf import HERE, RT, PROTOCOL, disassemble, loads, mapped, profiles, sha

BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"


def sites(path, data):
    """Locate and check the exact boot save, restore, and following linked instructions."""
    instructions = list(disassemble(path, ["--disassemble=init_sys_state"]))
    result = {}
    segments = loads(data)
    for name, opcode in (("xsave", b"\x41\x0f\xae\x26"), ("xrstor", b"\x41\x0f\xae\x2e")):
        index, = [i for i, row in enumerate(instructions) if row[3].split()[0] == name]
        for label, row in ((name, instructions[index]), (name + "_after", instructions[index + 1])):
            section, addr, bytes_, asm = row
            physical, by_elf = mapped(data, segments, addr, len(bytes_))
            assert section == ".boot" and bytes_ == by_elf
            result[label] = {"virtual": addr, "physical": physical, "bytes": bytes_.hex(), "assembly": asm}
        assert result[name]["bytes"] == opcode.hex()
        assert result[name + "_after"]["virtual"] == result[name]["virtual"] + len(opcode)
    return result


def observe(args, tools, io, media, linked, config):
    """Read the same boot FPU area around exact single-instruction steps."""
    cfg, rc = io / "pc99.bochsrc", io / "observer.rc"
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], media, io))
    snap = ["r", "creg", "sreg", "fpu", "sse"]
    rc.write_text("\n".join([f"lbreak {linked['xsave']['virtual']:#x}", "c", *snap,
                              'writemem "before.bin" r14 0x240', "delete 1", "step 1", *snap,
                              'writemem "saved.bin" r14 0x240', f"lbreak {linked['xrstor']['virtual']:#x}",
                              "c", *snap, 'writemem "restore.bin" r14 0x240',
                              "delete 2", "step 1", *snap, "lbreak 0x40000a", "c", "r", "sreg", "q", ""]))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    command = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    result = subprocess.run([tools["script"], "-q", "-e", "-f", "-c", join(command), "/dev/null"], cwd=io,
                            env=env, input="", text=True, capture_output=True, timeout=95)
    assert result.returncode == 0 and not result.stderr, (result.stderr, result.stdout[-4500:])
    assert "Loading pinned source boot fixture" in (io / "serial.log").read_text()
    text = result.stdout[result.stdout.index("(0) Breakpoint 1,"):]
    text = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", text)
    dumps = {name: (io / f"{name}.bin").read_bytes().hex() for name in ("before", "saved", "restore")}
    return {"checkpoints": text.splitlines(), "memory": dumps}


def main():
    """Bind the two normal outcomes to their exact stock image and original inert media."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("images", "grub_tools", "bochs_tools"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    images = profiles(args.images)
    grub = runpy.run_path(str(GRUB / "check.py"))
    boot = runpy.run_path(str(BOOT / "check.py"))
    sparse = runpy.run_path(str(XSAVE / "check.py"))["sparse_media"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "script")})
    tools.update({"bochs-bin": args.bochs_tools / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    identities = {p.name: sha(p.read_bytes()) for p in (*tools.values(), *plugins)}
    original = json.loads((BOOT / "evidence.json").read_bytes())
    assert all(original["tool_artifacts"][name] == digest for name, digest in identities.items())
    runs = {}
    with TemporaryDirectory(prefix="rt38-m1-boot-fpu-") as directory:
        scratch = Path(directory)
        for name in PROTOCOL["profiles"]:
            path, data, identity = images[name]
            linked = sites(path, data)
            root = scratch / name
            root.mkdir()
            iso, media = sparse(grub, tools, args, root, path)
            assert original["results"][name]["media"] == media
            assert identity["elf_sha256"] == media["kernel_sha256"]
            runs[name] = {"media": media, "linked": linked, **observe(args, tools, root, iso, linked, boot["configuration"])}
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                                    "tools": identities, "runs": runs}, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
