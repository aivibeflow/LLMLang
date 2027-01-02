"""Observe an owned guard alias and ordinary copy replies on exact PC99 ELFs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join, split
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent


def load(study, file="check.py"):
    return runpy.run_path(str(RT / study / file))


def sha(data):
    return sha256(data).hexdigest()


def symbols(image):
    return {
        name: int(address, 16)
        for address, name in re.findall(
            r"(?m)^([0-9a-f]+) [tT] (\w+)$",
            subprocess.check_output(["/usr/bin/nm", image], text=True),
        )
    }


def site(row, data, elf):
    section, address, opcode, instruction = row
    physical, actual = elf["mapped"](data, elf["loads"](data), address, len(opcode))
    assert section == ".text" and actual == opcode
    return {
        "entry": address, "physical": physical, "bytes": opcode.hex(), "instruction": instruction,
    }


def linked_sites(path, data, elf):
    names = symbols(path)
    decoder = list(elf["disassemble"](path, ["--disassemble=decodeCNodeInvocation"]))
    # The stock decoder inlines lookupSourceSlot's argument adaptation.
    source = [
        row for index, row in enumerate(decoder)
        if row[3].endswith("<lookupSlotForCNodeOp>")
        and any(re.fullmatch(r"mov\s+edi,0x1", prior[3]) for prior in decoder[index - 6:index])
    ]
    source_call = next(row for row in source if row[1] < names["decodeCNodeInvocation"] + 0x200)
    insertion = next(iter(elf["disassemble"](path, ["--disassemble=cteInsert"])))
    assert insertion[1] == names["cteInsert"]
    return {
        "sourceLookupCall": site(source_call, data, elf),
        "cteInsert": site(insertion, data, elf),
        "lookupTarget": names["lookupSlotForCNodeOp"],
    }


def fixture(root, source, build, helper):
    row, = [item for item in json.loads((build / "compile_commands.json").read_bytes())
            if item["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [argument for argument in split(row["command"]) if argument.startswith("-I")]
    command = [
        "/usr/bin/gcc", "-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding",
        "-fno-builtin", "-fno-pic", "-fno-pie", "-fno-stack-protector", "-fno-asynchronous-unwind-tables",
        "-Werror", *includes, f"-ffile-prefix-map={source}=/sel4", f"-ffile-prefix-map={root}=/build",
        f"-ffile-prefix-map={HERE}=/fixture",
    ]
    for filename, output in ((HERE / "probe.c", "probe.o"), (row["file"], "bootinfo.o")):
        helper["execute"]([*command, "-c", filename, "-o", output], root)
    helper["execute"](["/usr/bin/as", "--64", HERE / "probe.S", "-o", "entry.o"], root)
    user = root / "probe.elf"
    helper["execute"](["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                       "-T", RT / "PC99-TWO-READY-QUEUE-01" / "probe.ld", "-o", user,
                       "entry.o", "probe.o", "bootinfo.o"], root)
    return user


def observe(args, tools, root, iso, linked, user, config):
    """Read linked entries and naturally returned user receipts without guest writes."""
    rc, cfg = root / "observer.rc", root / "pc99.bochsrc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    lookup = linked["sourceLookupCall"]
    insert = linked["cteInsert"]
    cmd = [f"lbreak {user['start_guard_fixture']:#x}", "c",
           f"lbreak {lookup['entry']:#x}", f"lbreak {insert['entry']:#x}",
           f"lbreak {user['report_guard']:#x}"]
    report = ("r", "sreg")
    for index in range(4):
        cmd.extend(("c", *report))
        if index == 0:
            cmd.append(f'writemem "lookup-opcode.bin" rip {len(bytes.fromhex(lookup["bytes"]))}')
        if index != 2:
            cmd.extend(("c", *report, f'writemem "dest-before-{index}.bin" rcx 0x20'))
            if index == 0:
                cmd.append(f'writemem "insert-opcode.bin" rip {len(bytes.fromhex(insert["bytes"]))}')
        cmd.extend(("c", *report, f'writemem "user-{index}.bin" rdi 0x60'))
    rc.write_text("\n".join((*cmd, "q", "")))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    invocation = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    process = subprocess.run(
        [tools["pty"], "-q", "-e", "-f", "-c", join(invocation), "/dev/null"],
        cwd=root, env=env, input="", text=True, capture_output=True, timeout=60,
    )
    assert process.returncode == 0 and not process.stderr, (process.stderr, process.stdout[-3000:])
    trace = process.stdout[process.stdout.index("(0) Breakpoint 1,"):]
    trace = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", trace)
    return {"trace": trace.splitlines(), "memory": {p.stem: p.read_bytes().hex() for p in root.glob("*.bin")}}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "images", "grub_tools", "bochs_tools"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    boot = load("SEL4-X64-BOCHS-BOOT-01")
    kernel = load("SEL4-X64-BUILD-SCOPE-01")
    helper = load("PC99-TWO-READY-QUEUE-01")
    elf = load("PC99-M1-TRANSITION-CENSUS-01", "elf.py")
    commands, env, versions = kernel["tools"](args.build_tools)
    prior = json.loads((RT / "SEL4-X64-BUILD-SCOPE-01/evidence.json").read_bytes())
    assert prior["tools"] == versions
    pinned = json.loads((RT / "SEL4-X64-XSAVE-BOOT-01/default-configuration.json").read_bytes())
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    identities = {file.name: sha(file.read_bytes()) for file in tools.values()}
    previously = json.loads((RT / "SEL4-X64-BOCHS-BOOT-01/evidence.json").read_bytes())["tool_artifacts"]
    assert all(previously[name] == digest for name, digest in identities.items())
    out = {}
    with TemporaryDirectory(prefix="rt38-own-cnode-") as directory:
        root = Path(directory)
        src, count = kernel["checked_source"](args.archive, args.tree, root)
        assert count == 1010
        work = root / "fixture"
        work.mkdir()
        build, config = helper["configurations"](work, src, commands, env, 50, pinned)
        assert config["MAX_NUM_BOOTINFO_UNTYPED_CAPS"] == "50"
        probe = fixture(work, src, build, helper)
        user_symbols = symbols(probe)
        user = {name: user_symbols[name] for name in ("start_guard_fixture", "report_guard")}
        for name, (path, data, expected) in elf["profiles"](args.images).items():
            scratch = root / name
            scratch.mkdir()
            linked = linked_sites(path, data, elf)
            iso, media = helper["media"](scratch, args, tools, path, probe)
            assert media["kernel"] == expected["elf_sha256"]
            out[name] = {"media": media, "sites": linked, "user_sites": user,
                         **observe(args, tools, scratch, iso, linked, user, boot["configuration"])}
    args.raw.write_text(json.dumps({
        "protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
        "build_tools": versions, "emulator_tools": identities,
        "source_archive_sha256": sha(args.archive.read_bytes()),
        "source_tree_sha256": sha(args.tree.read_bytes()),
        "fixture_inputs": {name: sha((HERE / name).read_bytes()) for name in ("probe.c", "probe.S")},
        "profiles": out,
    }, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
