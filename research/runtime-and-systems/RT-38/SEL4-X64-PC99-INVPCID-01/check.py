"""Observe issue and retirement of the pinned kernel's boot-time INVPCID."""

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
PIN = "e74323c3d7ea385937b599436bc3249ab0d704d5"
PREVIOUS = {key: HERE.parent / directory for key, directory in (
    ("build", "SEL4-X64-BUILD-SCOPE-01"), ("grub", "SEL4-X64-BOOT-QUALIFICATION-01"),
    ("bochs", "SEL4-X64-BOCHS-BOOT-01"))}
PROBE = 0x40000A
MARKER = 0x4C4C4D4C50433939


def sha(blob):
    """Identify exact source, executable and media bytes."""
    return sha256(blob).hexdigest()


def exact(path):
    """Verify the current predecessor against its immutable publication."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert path.read_bytes() == blob
    return blob


def source_binding(source):
    """Locate the global invalidation rule and its kernel window call."""
    paths = ("include/arch/x86/arch/64/mode/machine.h", "src/arch/x86/64/kernel/vspace.c")
    machine, vspace = ((source / path).read_bytes() for path in paths)
    assert re.search(rb"#define INVPCID_TYPE_ALL_GLOBAL\s+2\b", machine)
    assert re.search(rb"static inline void invalidateLocalTranslationAll\(void\)\s*\{\s*"
                     rb"invalidateLocalPCID\(INVPCID_TYPE_ALL_GLOBAL, \(void \*\)0, 0\);\s*\}", machine)
    assert b"desc.asid = asid & 0xfff;" in machine and b"desc.addr = (uint64_t)vaddr;" in machine
    assert b'asm volatile("invpcid %1, %0" :: "r"(type), "m"(desc));' in machine
    assert b"invalidateLocalTranslationAll();" in vspace
    return {paths[0]: sha(machine), paths[1]: sha(vspace)}


def target(kernel, objdump):
    """Identify the instruction inside the linked kernel-window routine."""
    text = subprocess.check_output([objdump, "-d", "--disassemble=map_kernel_window", kernel], text=True)
    (pc, code), = re.findall(r"^([0-9a-f]+):\s+((?:[0-9a-f]{2} )+[0-9a-f]{2})\s+invpcid\s+\(%rsp\),%rdx$",
                             text, re.MULTILINE)
    opcode = bytes.fromhex(code)
    assert opcode == bytes.fromhex("660f38821424")
    return int(pc, 16), opcode


def registers(trace, names):
    """Read exact debugger word values, preserving their full context."""
    return {name.lower(): int(re.search(rf"^{name}(?:\s*:|=)\s*(?:0x)?([0-9a-f_]+)\b",
                                       trace, re.MULTILINE)[1].replace("_", ""), 16) for name in names}


def interpret(output, address, opcode):
    """Check instruction identity, descriptor, completion and the later user endpoint."""
    parts = re.split(r"(?m)^\(0\) Breakpoint ([12]), (0x[0-9a-f]+) in [^\n]+\n", output)
    assert len(parts) == 7, output[-5000:]
    _, first_id, first_pc, kernel, second_id, second_pc, user = parts
    assert (first_id, int(first_pc, 16), second_id, int(second_pc, 16)) == ("1", address, "2", PROBE)
    before, after = kernel.split("Next at t=", maxsplit=2)[1:]
    boot = registers(before, ("rip", "rdx", "rsp", "CR0", "CR3", "CR4", "EFER", "cs"))
    step = registers(after, ("rip", "rdx", "rsp"))
    entered_user = registers(user, ("rip", "r15", "CR3", "CR4", "cs"))
    assert boot["rip"] == address and boot["rdx"] == 2 and boot["cs"] & 3 == 0
    assert boot["cr4"] & (1 << 17) and boot["cr0"] & (1 << 31) and boot["efer"] & (1 << 10)
    assert f"; {opcode.hex()}" in before and "invpcid edx, xmmword ptr ss:[rsp]" in before
    (descriptor_address, dwords), = re.findall(
        r"^(0x[0-9a-f]+) <bogus\+\s+0>:\s+((?:0x[0-9a-f]{8}\s*){4})$", before, re.MULTILINE)
    lanes = [int(word, 16) for word in dwords.split()]
    assert int(descriptor_address, 16) == boot["rsp"] and lanes == [0, 0, 0, 0]
    assert step == {"rip": address + len(opcode), "rdx": boot["rdx"], "rsp": boot["rsp"]}
    assert entered_user["rip"] == PROBE and entered_user["r15"] == MARKER and entered_user["cs"] & 3 == 3
    assert entered_user["cr3"] & 4095 == 1 and entered_user["cr4"] & (1 << 17)
    return {"before": boot, "after_one_instruction": step, "user": entered_user,
            "descriptor_dwords": lanes, "instruction_bytes": opcode.hex()}, {
                "before": before.splitlines(), "after": after.splitlines(), "user": user.splitlines()}


def simulate(config, tools, args, root, iso, pc, opcode):
    """Observe one emulator instruction without modifying the boot image."""
    cfg = root / "pc99.bochsrc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    rc = root / "observe.rc"
    rc.write_text(f"lbreak {pc:#x}\nlbreak {PROBE:#x}\nc\nr\ncreg\nsreg\nx /4wx rsp\n"
                  "step 1\nr\nc\nr\ncreg\nsreg\nq\n")
    driver = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    reply = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"], cwd=root,
                           env=env, input="", text=True, capture_output=True, timeout=85)
    assert reply.returncode == 0 and not reply.stderr, (reply.returncode, reply.stdout[-4000:], reply.stderr)
    observed, raw = interpret(reply.stdout, pc, opcode)
    text = reply.stdout[reply.stdout.index("(0) Breakpoint 1,"):]
    descriptor = re.search(r"(?m)^0x[0-9a-f]+ <bogus\+\s+0>:\s+(?:0x00000000\s*){4}$", text)[0]
    next_pc = observed["after_one_instruction"]["rip"]
    rendered_pc = f"{next_pc:016x}"
    wrong_pc = f"{next_pc ^ 1:016x}"
    mutations = {
        "wrong-invalidation-type": text.replace("rdx: 00000000_00000002", "rdx: 00000000_00000001", 1),
        "changed-descriptor-word": text.replace(descriptor, descriptor.replace("0x00000000", "0x00000001", 1), 1),
        "wrong-retired-rip": text.replace(f"rip: {rendered_pc[:8]}_{rendered_pc[8:]}",
                                         f"rip: {wrong_pc[:8]}_{wrong_pc[8:]}", 1),
    }
    refused = {}
    for name, changed in mutations.items():
        assert changed != text
        try:
            interpret(changed, pc, opcode)
        except AssertionError:
            refused[name] = "refused"
        else:
            raise AssertionError(name)
    return observed | {"record_mutation_controls": refused}, raw


def main():
    """Rebuild and sample the same boot instruction on both exact profiles."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    inputs = [path / name for path in PREVIOUS.values() for name in ("check.py", "evidence.json")]
    inputs += [PREVIOUS["grub"] / name for name in ("probe.S", "probe.ld", "early.cfg")]
    hashes = {str(path.relative_to(ROOT)): sha(exact(path)) for path in inputs}
    previous = {key: json.loads((directory / "evidence.json").read_bytes()) for key, directory in PREVIOUS.items()}
    helpers = {key: runpy.run_path(str(directory / "check.py")) for key, directory in PREVIOUS.items()}
    compiler, env, versions = helpers["build"]["tools"](args.build_tools)
    assert versions == previous["build"]["tools"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "objdump")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    identities = {key: sha(path.read_bytes()) for key, path in tools.items()}
    assert all(identities[key] == previous["bochs"]["tool_artifacts"][path.name]
               for key, path in tools.items() if key != "objdump")
    raw, cases = {}, {}
    with TemporaryDirectory(prefix="llmlang-invpcid-") as tmp:
        root = Path(tmp)
        source, files = helpers["build"]["checked_source"](args.archive, args.tree, root)
        upstream = source_binding(source)
        for profile in ("upstream-default", "fastpath-disabled"):
            result = helpers["build"]["build"](source, profile, root, compiler, env)
            assert result == previous["build"]["profiles"][profile]
            built = root / f"build-{profile}"
            kernel = root / f"{profile}.elf"
            shutil.copyfile(built / "kernel.elf", kernel)
            shutil.rmtree(built)
            work = root / profile
            work.mkdir()
            iso, media = helpers["grub"]["make_iso"](args.grub_tools, tools, work, kernel, True)
            assert media == previous["bochs"]["results"][profile]["media"]
            pc, opcode = target(kernel, tools["objdump"])
            observed, trace = simulate(helpers["bochs"]["configuration"], tools, args, work, iso, pc, opcode)
            cases[profile] = {"media": media, "map_kernel_window_invpcid": observed}
            raw[profile] = trace
            shutil.rmtree(work)
    args.raw.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "checked_files": files,
                      "predecessors": hashes, "source_binding": upstream, "tool_sha256": identities,
                      "classification": "observed issue and retirement, no direct TLB-entry observations",
                      "profiles": cases}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
