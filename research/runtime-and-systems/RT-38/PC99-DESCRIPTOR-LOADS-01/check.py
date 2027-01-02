"""Observe normal descriptor installation on two unchanged PC99 boot subjects."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
TSS = RT / "PC99-TSS-IST-01"
BASE = RT / "PC99-M1-TRANSITION-CENSUS-01"
OPCODES = {"gdt": "0f0117", "idt": "0f011f", "ldt": "0f00d7"}


def sha(data):
    """Identify exact bytes used in the observation."""
    return sha256(data).hexdigest()


def source(archive, tree):
    """Derive the table sizes, null selector and expected gate privilege classes."""
    previous = json.loads((TSS / "protocol.json").read_bytes())
    assert sha(archive.read_bytes()) == previous["source_sha256"]
    assert sha(tree.read_bytes()) == previous["tree_sha256"]
    parsed = json.loads(tree.read_bytes())
    assert parsed["sha"] == PROTOCOL["upstream"] and not parsed["truncated"]
    pins = PROTOCOL["source_blobs"]
    assert {row["path"]: row["sha"] for row in parsed["tree"] if row["path"] in pins} == pins
    files = {}
    with tarfile.open(archive, "r|gz") as pack:
        for member in pack:
            path = member.name.partition("/")[2]
            if path in pins:
                data = pack.extractfile(member).read()
                assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == pins[path]
                files[path] = data.decode()
    assert files.keys() == pins.keys()
    implementation = files["src/arch/x86/64/kernel/vspace.c"]
    assert all(term in implementation for term in (
        "x64_install_gdt(&gdt_idt_ptr);", "x64_install_idt(&gdt_idt_ptr);", "x64_install_ldt(SEL_NULL);",
        "interrupt < int_trap_min && interrupt != int_software_break_request", "uint64_t dpl = 3;",
        "dpl = 0;", "idt_entry_interrupt_gate_new", "1,                                  /* present */",
        "1,                                  /* ist */", "SEL_CS_0,"))
    assembly = files["src/arch/x86/64/machine_asm.S"]
    assert re.search(r"\blgdt\s+\(%rdi\)", assembly)
    assert re.search(r"\blidt\s+\(%rdi\)", assembly)
    assert re.search(r"\blldt\s+%di", assembly)
    mode = files["include/arch/x86/arch/64/mode/object/structures.h"]
    constants = files["include/arch/x86/arch/object/structures.h"]
    assert "#define SEL_NULL    GDT_NULL" in constants and "#define SEL_CS_0    (GDT_CS_0 << 3)" in constants
    number = lambda pattern, text: int(re.search(pattern, text, re.MULTILINE)[1])
    platform = files["include/plat/pc99/plat/machine.h"]
    last, = [int(line) for line in re.findall(r"#else\s+int_irq_max\s+=\s+(\d+),[^\n]*\n#endif\s+int_trap_min,", platform)]
    return {"gdt_entries": number(r"^#define GDT_ENTRIES\s+(\d+)", mode),
            "selector": number(r"^#define GDT_CS_0\s+(\d+)", mode) * 8,
            "null": number(r"^#define GDT_NULL\s+(\d+)", mode),
            "last_irq": last, "break_vector": number(r"^\s+int_software_break_request\s+=\s+(\d+),", platform),
            "vectors": number(r"^\s+int_max\s+=\s+(\d+)", platform) + 1}


def linked(path, data, elf):
    """Check all three two-boundary instructions and each linked IDT stub."""
    symbols = subprocess.check_output(["/usr/bin/nm", "-n", path], text=True)
    targets = {int(name, 16): int(addr, 16) for addr, name in
               re.findall(r"(?m)^([0-9a-f]+) T int_([0-9a-f]{2})$", symbols)}
    assert sorted(targets) == list(range(256)) and len(set(targets.values())) == 256
    segments = elf["loads"](data)
    sites = {}
    for name, opcode in OPCODES.items():
        addr = int(re.search(rf"(?m)^([0-9a-f]+) T x64_install_{name}$", symbols)[1], 16)
        rows = list(elf["disassemble"](path, [f"--disassemble=x64_install_{name}"]))
        assert rows[0][1] == addr and rows[0][2].hex() == opcode
        assert rows[1][1] == addr + len(bytes.fromhex(opcode))
        operands = []
        for section, pc, encoding, _ in rows[:2]:
            physical, bytes_ = elf["mapped"](data, segments, pc, len(encoding))
            assert section == ".text" and bytes_ == encoding
            operands.append({"virtual": pc, "physical": physical, "bytes": encoding.hex()})
        sites[name] = operands
    assert all(elf["mapped"](data, segments, pc, 1) is not None for pc in targets.values())
    return {"sites": sites, "idt_symbols": [targets[i] for i in range(256)]}


def observe(args, tools, work, iso, static, idt, config):
    """Read architected descriptor state and the complete installed IDT during normal boot."""
    cfg, rc = work / "pc99.bochsrc", work / "observer.rc"
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, work))
    commands = []
    for count, (name, pair) in enumerate(static["sites"].items(), start=1):
        commands.extend((f"lbreak {pair[0]['virtual']:#x}", "c", "r", "sreg"))
        if name in ("gdt", "idt"):
            commands.append(f'writemem "{name}-operand.bin" rdi 0xa')
        commands.extend((f"delete {count}", "step 1", "r", "sreg"))
        if name == "idt":
            commands.append(f'writemem "installed-idt.bin" {idt:#x} 0x1000')
    commands.extend(("lbreak 0x40000a", "c", "r", "sreg", "q", ""))
    rc.write_text("\n".join(commands))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    process = subprocess.run([tools["script"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"],
                             cwd=work, env=env, input="", text=True, capture_output=True, timeout=95)
    assert process.returncode == 0 and not process.stderr, process.stdout[-4000:]
    assert "Loading pinned source boot fixture" in (work / "serial.log").read_text()
    tail = process.stdout[process.stdout.index("(0) Breakpoint 1,"):]
    tail = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", tail)
    return {"captured_idt_base": idt, "trace": tail.splitlines(),
            "dumps": {path.stem: path.read_bytes().hex() for path in sorted(work.glob("*.bin"))}}


def main():
    """Replay ordinary descriptor loads through an unchanged known endpoint."""
    cli = argparse.ArgumentParser(description=__doc__)
    for key in ("archive", "tree", "images", "grub_tools", "bochs_tools"):
        cli.add_argument(key, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    assert all(sha((RT / name).read_bytes()) == digest for name, digest in PROTOCOL["inputs"].items())
    expectation = source(args.archive, args.tree)
    elf = runpy.run_path(str(BASE / "elf.py"))
    images = elf["profiles"](args.images)
    boot = runpy.run_path(str(BOOT / "check.py"))
    grub = runpy.run_path(str(RT / "SEL4-X64-BOOT-QUALIFICATION-01/check.py"))
    sparse = runpy.run_path(str(RT / "SEL4-X64-XSAVE-BOOT-01/check.py"))["sparse_media"]
    tss_trace = json.loads((TSS / "raw-observation.json").read_bytes())
    pinned_boot = json.loads((BOOT / "evidence.json").read_bytes())
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "script")})
    tools.update({"bochs-bin": args.bochs_tools / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    digests = {p.name: sha(p.read_bytes()) for p in (*tools.values(), *plugins)}
    assert all(pinned_boot["tool_artifacts"][name] == value for name, value in digests.items())
    results = {}
    with TemporaryDirectory(prefix="rt38-descriptor-loads-") as directory:
        for profile, (path, data, prior) in images.items():
            root = Path(directory) / profile
            root.mkdir()
            static = linked(path, data, elf)
            previous = "\n".join(tss_trace["runs"][profile]["trace"])
            match = re.search(r"(?m)^idtr:base=(0x[0-9a-f]+),", previous)
            idt = int(match[1], 16)
            iso, media = sparse(grub, tools, args, root, path)
            assert media == pinned_boot["results"][profile]["media"] and media["kernel_sha256"] == prior["elf_sha256"]
            results[profile] = {"media": media, "linked": static,
                                **observe(args, tools, root, iso, static, idt, boot["configuration"])}
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "tools": digests,
                                    "source_rules": expectation, "profiles": results}, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
