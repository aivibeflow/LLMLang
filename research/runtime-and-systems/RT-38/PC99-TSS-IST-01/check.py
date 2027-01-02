"""Observe ordinary PC99 long-mode LTR and the timer's hardware stack selection."""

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
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
TIMER = RT / "SEL4-X64-PC99-TIMER-IRQ-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
DISPATCH = RT / "SEL4-X64-YIELD-DISPATCH-01"
ENV = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin"}
PROBE = 0x40000A
CONTROL_STEPS = 32


def sha(data):
    """Identify the linked, source and observed input bytes."""
    return sha256(data).hexdigest()


def source(archive, tree, protocol):
    """Derive the installed selector, GDT length and stack reservation from pinned sources."""
    assert sha(archive.read_bytes()) == protocol["source_sha256"]
    assert sha(tree.read_bytes()) == protocol["tree_sha256"]
    snapshot = json.loads(tree.read_bytes())
    assert snapshot["sha"] == protocol["upstream"] and not snapshot["truncated"]
    pins = protocol["source_blobs"]
    assert {row["path"]: row["sha"] for row in snapshot["tree"] if row["path"] in pins} == pins
    contents = {}
    with tarfile.open(archive, "r|gz") as package:
        for member in package:
            path = member.name.partition("/")[2]
            if path in pins:
                data = package.extractfile(member).read()
                assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == pins[path]
                contents[path] = data.decode()
    assert contents.keys() == pins.keys()
    root = "include/arch/x86/arch/"
    const = contents[root + "64/mode/object/structures.h"]
    gdt_count = int(re.search(r"(?m)^#define GDT_ENTRIES\s+(\d+)", const)[1])
    tss_entry = int(re.search(r"(?m)^#define GDT_TSS\s+(\d+)", const)[1])
    assert "(GDT_TSS << 3)" in contents[root + "object/structures.h"]
    state = contents[root + "64/mode/model/statedata.h"]
    stack_words = int(re.search(r"(?m)^#define IRQ_STACK_SIZE\s+(\d+)", state)[1])
    assert "tss_io_t x86KStss;" in contents[root + "model/statedata.h"]
    assert "field ist1_l" in contents[root + "64/mode/object/structures.bf"]
    impl = contents["src/arch/x86/64/kernel/vspace.c"]
    assert "x64_install_tss(SEL_TSS);" in impl
    assert "base = (word_t)&x64KSIRQStack[CURRENT_CPU_INDEX()][IRQ_STACK_SIZE];" in impl
    assert "base >> 32, base & 0xffffffff,  /* ist 1 */" in impl
    assert re.search(r"(?m)^\s+9,\s+/\* desc type \*/$", impl)
    vector = int(re.search(r"\bint_timer\s+=\s+(\d+),", contents["include/plat/pc99/plat/machine.h"])[1])
    assert f"INT_HANDLER_WITHOUT_ERR_CODE({vector:02x},0)" in contents["src/arch/x86/64/traps.S"]
    return {"gdt_entries": gdt_count, "tss_selector": tss_entry << 3,
            "irq_stack_top_words": stack_words, "vector": vector}


def linked(kernel, build, boot, irq, expectation, dispatch, objdump):
    """Use ELF and disassembly to bind every measured address to this exact kernel."""
    data = kernel.read_bytes()
    assert sha(data) == build["elf_sha256"]
    output = subprocess.check_output([objdump, "-wd", "--disassemble=x64_install_tss", kernel], text=True)
    entry = int(re.search(r"(?m)^([0-9a-f]+) <x64_install_tss>:", output)[1], 16)
    assert re.search(r"(?m)^\w+:\s+0f 00 df\s+ltr\s+%edi$", output)
    assert dispatch["loaded_bytes"](data, entry, 4) == bytes.fromhex("0f 00 df c3")
    caller = subprocess.check_output([objdump, "-wd", "--disassemble=init_dtrs", kernel], text=True)
    # GCC emits a tail jump at the end of the ordinary GDT, IDT and LDT installation.
    assert re.search(
        rf"mov\s+\$0x{expectation['tss_selector']:x},%edi\n[0-9a-f]+:.*add\s+\$0x8,%rsp\n"
        rf"[0-9a-f]+:\s+e9 .*jmp\s+{entry:x} <x64_install_tss>",
        caller)
    symbols = subprocess.check_output(["/usr/bin/nm", "-S", kernel], text=True)
    table = {name: (int(base, 16), int(size, 16)) for base, size, name in
             re.findall(r"(?m)^([0-9a-f]+) ([0-9a-f]+) \w (\w+)$", symbols)}
    state, _ = table["x86KSGlobalState"]
    stack, size = table["x64KSIRQStack"]
    int_stub, _ = table[f"int_{expectation['vector']:02x}"]
    assert dispatch["loaded_bytes"](data, int_stub, 2) == b"\x6a\x00"
    assert irq["sites"]["entry_frame"]["pc"] == int_stub + 2
    user = "\n".join(boot["debugger_breakpoint_and_registers"])
    gdt = int(re.search(r"(?m)^gdtr:base=(0x[0-9a-f]+),", user)[1], 16)
    idt = int(re.search(r"(?m)^idtr:base=(0x[0-9a-f]+),", user)[1], 16)
    gate = idt + 16 * expectation["vector"]
    assert gate == irq["gate"]
    return {"ltr": entry, "ltr_bytes": "0f00df", "after_ltr": entry + 3, "tss": state, "gdt": gdt, "idt": idt,
            "gdt_tss": gdt + expectation["tss_selector"], "irq_stack": stack, "irq_stack_bytes": size,
            "timer_gate": gate, "timer_stub": int_stub}


def readout(args, tools, bochs, root, iso, loc):
    """Read Boot-Time descriptor state and the natural timer frame with no guest writes."""
    config, script = root / "pc99.bochsrc", root / "observe.rc"
    config.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    snap = ["r", "sreg", "creg"]
    reads = [f"x /4wx {loc['gdt_tss']:#x}", f"x /26wx {loc['tss']:#x}"]
    commands = [f"lbreak {loc['ltr']:#x}", "c", *snap, *reads, "delete 1",
                "step 1", *snap, *reads,
                f"lbreak {PROBE:#x}", "c", *snap, f"x /4wx {loc['timer_gate']:#x}", "delete 2",
                f"lbreak {loc['timer_stub'] + 2:#x}", f"step {CONTROL_STEPS}", *snap,
                "c", *snap, "x /12wx rsp", "q", ""]
    script.write_text("\n".join(commands))
    env = ENV | {"BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    cmd = [str(tools["emulator"]), "-q", "-f", str(config), "-debugger", "-rc", str(script)]
    result = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(cmd), "/dev/null"],
                            cwd=root, env=env, input="", text=True, capture_output=True, timeout=100)
    assert result.returncode == 0 and not result.stderr, (result.stderr, result.stdout[-5000:])
    assert "Loading pinned source boot fixture" in (root / "serial.log").read_text()
    # Retain every debugger line from the first sample. Only wall-time-dependent tick labels are normalized.
    start = re.search(r"(?m)^\(0\) Breakpoint 1, ", result.stdout).start()
    trace = result.stdout[start:]
    return re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", trace).splitlines()


def main():
    """Replay the two exact existing kernel ELFs using the unchanged prior inert module."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    protocol_bytes = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(protocol_bytes)
    for name, expected in protocol["inputs"].items():
        assert sha((RT / name).read_bytes()) == expected, name
    expectation = source(args.archive, args.tree, protocol)
    grub, bochs, xsave, dispatch = (runpy.run_path(str(directory / "check.py"))
                                   for directory in (GRUB, BOOT, XSAVE, DISPATCH))
    prior = json.loads((BOOT / "evidence.json").read_bytes())
    boot_raw = json.loads((BOOT / "raw-observation.json").read_bytes())["seed_37"]
    timer = json.loads((TIMER / "evidence.json").read_bytes())["profiles"]
    build = json.loads((BUILD / "evidence.json").read_bytes())["profiles"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "objdump", "nm")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    files = [*tools.values(), *sorted((args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")
                                     .glob("libbx_*.so.0.0.0"))]
    identities = {path.name: sha(path.read_bytes()) for path in files}
    assert all(identity == prior["tool_artifacts"][name] for name, identity in identities.items()
               if name not in ("nm", "objdump"))
    runs = {}
    for name in protocol["profiles"]:
        kernel = args.images / (name + ".elf")
        loc = linked(kernel, build[name], boot_raw[name], timer[name], expectation, dispatch, tools["objdump"])
        with TemporaryDirectory(prefix="pc99-tss-") as temp:
            root = Path(temp)
            iso, media = xsave["sparse_media"](grub, tools, args, root, kernel)
            assert media == prior["results"][name]["media"]
            runs[name] = {"linked": loc, "media": media, "trace": readout(args, tools, bochs, root, iso, loc)}
    result = {"protocol_sha256": sha(protocol_bytes), "expectation": expectation, "tools_sha256": identities,
              "control_steps": CONTROL_STEPS, "runs": runs}
    args.raw.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
