"""Observe the normal two-core affinity transition on the exact existing kernel."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join, split
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
SMP = RT / "PC99-SMP-STARTUP-01"
PREV = RT / "PC99-SMP-RESCHEDULE-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
OLD = RT / "PC99-TWO-READY-QUEUE-01"
STALL = RT / "PC99-SMP-STALL-01"


def sha(raw):
    """Identify exact observed bytes and prerequisites."""
    return sha256(raw).hexdigest()


def fixture(root, args, compiler, env, previous, helper, elf):
    """Generate matching released libsel4 headers and compile the control pair."""
    execute = helper["execute"]
    build = root / "build"
    options = json.loads((SMP / "protocol.json").read_bytes())["build_flags"]
    flags = [f"-D{k}={v}" for k, v in options.items()]
    flags += ["-DKernelMaxNumNodes=2", "-DKernelMaxNumBootinfoUntypedCaps=128",
              "-DLibSel4UseThreadLocals=OFF", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON"]
    execute([compiler["cmake"], "-S", args.source, "-B", build, "-G", "Ninja", "-C",
             args.source / "configs/X64_verified.cmake", *flags], root, env)
    execute([compiler["ninja"], "-C", build, "-j2", "cmake_object_order_depends_target_sel4"], root, env)
    assert json.loads((build / "gen_config/kernel/gen_config.json").read_bytes()) == previous["kernel_settings"]["128"]
    row, = [row for row in json.loads((build / "compile_commands.json").read_bytes())
            if row["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [arg for arg in split(row["command"]) if arg.startswith("-I")]
    flags = ["-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding", "-fno-builtin", "-fno-pic",
             "-fno-pie", "-fno-stack-protector", "-fno-asynchronous-unwind-tables", "-Werror", *includes,
             f"-ffile-prefix-map={args.source}=/sel4", f"-ffile-prefix-map={root}=/build",
             f"-ffile-prefix-map={HERE}=/fixture"]
    for filename, name in ((HERE / "probe.c", "probe.o"), (row["file"], "bootinfo.o")):
        execute(["/usr/bin/gcc", *flags, "-c", filename, "-o", name], root)
    images = {}
    for mode, cpu in PLAN["cases"].items():
        entry, image = root / f"{mode}.o", root / f"{mode}.elf"
        execute(["/usr/bin/as", "--64", "--defsym", f"requested_cpu={cpu}", HERE / "probe.S", "-o", entry], root)
        execute(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                 "-T", STALL / "probe.ld", "-o", image, entry, "probe.o", "bootinfo.o"], root)
        ids = subprocess.check_output(["/usr/bin/nm", image], text=True)
        expected = ("before_affinity", "after_affinity", "child_loop", "child_continue", "destination_core",
                    "child_stack_top", "probe_stage", "probe_status", "setup_failed")
        symbols = {name: int(re.search(rf"(?m)^([0-9a-f]+) \w {name}$", ids)[1], 16) for name in expected}
        images[mode] = image, symbols
    load = elf["loaded_bytes"]
    left, ly = images["migrate"]
    right, ry = images["keep"]
    assert ly == ry
    data, other = left.read_bytes(), right.read_bytes()
    word = ly["destination_core"]
    assert load(data, word, 8) == bytes(8) and load(other, word, 8) == b"\1" + bytes(7)
    table = struct.unpack_from("<Q", data, 32)[0]
    width, count = struct.unpack_from("<HH", data, 54)
    for k in range(count):
        kind, _, off, va, _, size, _, _ = struct.unpack_from("<II6Q", data, table + k * width)
        if kind == 1 and size:
            expected = data[off:off + size]
            if va <= word < va + size:
                delta = word - va
                expected = expected[:delta] + b"\1" + expected[delta + 1:]
            assert load(other, va, size) == expected
    return images


def linked(path, load, elf):
    """Pin the actual affinity store and its fall-through in the stock kernel."""
    rows = list(elf["disassemble"](path, ["--disassemble=decodeTCBInvocation"]))
    idx, = [i for i, row in enumerate(rows) if re.fullmatch(r"mov\s+QWORD PTR \[rbx\+0x378\],rbp", row[3])]
    start, = [i for i, row in enumerate(rows) if re.fullmatch(r"cmp\s+rbp,QWORD PTR \[rbx\+0x378\]", row[3])]
    assert start < idx and rows[start + 1][2][0] == 0x74
    assert rows[start + 1][1] + 2 + int.from_bytes(rows[start + 1][2][1:], "little", signed=True) == rows[idx + 1][1]
    result = {}
    data = path.read_bytes()
    for label, row in (("entry", rows[start]), ("write", rows[idx]), ("written", rows[idx + 1])):
        _, pc, opcode, _ = row
        assert load(data, pc, len(opcode)) == opcode
        result[label] = {"pc": pc, "bytes": opcode.hex()}
    assert result["entry"]["bytes"] == "483bab78030000"
    assert result["write"]["bytes"] == "4889ab78030000"
    symbols = subprocess.check_output(["/usr/bin/nm", path], text=True)
    start = int(re.search(r"(?m)^([0-9a-f]+) T start_boot_aps$", symbols)[1], 16)
    result["ap_start"] = {"pc": start, "bytes": load(data, start, 7).hex()}
    startup = list(elf["disassemble"](path, ["--disassemble=start_boot_aps"]))
    sipi, = [i for i, row in enumerate(startup) if row[2].hex() == "c70425000300c001060000"]
    _, pre, setup, _ = startup[sipi - 1]
    assert setup.hex() == "890425100300c0" and pre + len(setup) == startup[sipi][1]
    result["pre_sipi"] = {"pc": pre, "bytes": setup.hex()}
    return result


def observe(args, tools, work, iso, ids, sites, mode, config):
    """Preserve both CPU views, the affinity word, and the resumed child endpoint."""
    rc, cfg = work / "observe.rc", work / "pc99.bochsrc"
    observer = json.loads((HERE / "startup-protocol.json").read_bytes())
    quantum = observer["shared_quantum"]
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, work)
                   .replace("count=1,", f"count=2, quantum={quantum},"))
    both = ("cpu 0", "r", "sreg", "cpu 1", "r", "sreg", "cpu 0")
    cmds = [f"lbreak {sites['ap_start']['pc']:#x}", f"lbreak {sites['pre_sipi']['pc']:#x}",
            "c", "delete 1", "c", "delete 2", "step all 1",
            f"lbreak {ids['setup_failed']:#x}", f"lbreak {ids['before_affinity']:#x}",
            "c", *both, "delete 4", f"lbreak {sites['entry']['pc']:#x}", "c", *both,
            'writemem "old.bin" rbx+0x378 0x8', "delete 5",
            f"lbreak {sites['write']['pc']:#x}", f"lbreak {ids['after_affinity']:#x}"]
    if mode == "migrate":
        cmds += ["c", *both, "delete 6", "step 0 1", *both,
                 'writemem "new.bin" rbx+0x378 0x8']
    cmds += ["c", *both, f'writemem "status.bin" {ids["probe_status"]:#x} 0x38',
             f"lbreak {ids['child_continue']:#x}", "c", *both, "q", ""]
    rc.write_text("\n".join(cmds))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    replay = subprocess.run([tools["script"], "-q", "-e", "-f", "-c", join(launch), str(work / "transcript")],
                            cwd=work, env=env, input="", text=True, capture_output=True, timeout=150)
    assert replay.returncode == 0 and not replay.stderr, replay.stdout[-4000:]
    text = replay.stdout[replay.stdout.index("(0) Breakpoint 1,"):]
    kept = [line for line in text.splitlines() if re.match(
        r"^\([01]\) (?:Breakpoint|\[0x)|^CPU[01]:$|^(?:rip|rdi|rsi|rbx|rbp|r15|rsp|cs):", line)]
    log = (work / "bochs.log").read_text()
    assert f"SMP support: yes, quantum={quantum}" in log
    apic = [line for line in log.splitlines() if re.search(
        r"Deliver (?:INIT|Start Up) IPI|CPU 1 started up|cpu software reset|Halting until SIPI", line)]
    return {"trace": kept, "apic_log": apic, "memory": {p.stem: p.read_bytes().hex() for p in work.glob("*.bin")}}


def main():
    """Pin archived SMP scope and replay both ordinary requests in a fresh user fixture."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "tree", "build_tools", "grub_tools", "bochs", "kernel"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    assert sha(args.kernel.read_bytes()) == PLAN["kernel_sha256"]
    assert all(sha((RT / name).read_bytes()) == digest for name, digest in PLAN["inputs"].items())
    smp, build, boot, helper, elf, instructions = [runpy.run_path(str(p / "check.py")) if p.is_dir() else runpy.run_path(str(p))
        for p in (SMP, RT / "SEL4-X64-BUILD-SCOPE-01", BOOT, OLD, RT / "SEL4-X64-YIELD-DISPATCH-01",
                  RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py")]
    source = smp["check_source"](args.source, args.tree, build)
    for name, digest in PLAN["source_blobs"].items():
        value = (args.source / name).read_bytes()
        assert sha1(f"blob {len(value)}\0".encode() + value).hexdigest() == digest
    source_code = (args.source / "src/model/smp.c").read_text()
    assert "if (new_core == tcb->tcbAffinity)" in source_code and "tcb->tcbAffinity = new_core;" in source_code
    assert "migrateTCB(thread, affinity);" in (args.source / "src/object/tcb.c").read_text()
    previous = json.loads((PREV / "raw-observation.json").read_bytes())
    assert previous["runs"]["remote"]["media"]["kernel"] == PLAN["kernel_sha256"]
    compiler, env, versions = build["tools"](args.build_tools)
    assert versions == json.loads((SMP / "evidence.json").read_bytes())["build_tools"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "script")})
    tools.update({"bochs-bin": args.bochs / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    tool_ids = {p.name: sha(p.read_bytes()) for p in (*tools.values(), *plugins)}
    assert all(previous["tools_sha256"][name] == digest for name, digest in tool_ids.items())
    sites = linked(args.kernel, elf["loaded_bytes"], instructions)
    runs = {}
    with TemporaryDirectory(prefix="rt38-affinity-migration-") as directory:
        root = Path(directory)
        images = fixture(root, args, compiler, env, previous, helper, elf)
        for mode, (image, ids) in images.items():
            work = root / mode
            work.mkdir()
            iso, identity = helper["media"](work, args, tools, args.kernel, image)
            runs[mode] = {"media": identity, "user": ids, **observe(args, tools, work, iso, ids, sites, mode, boot["configuration"])}
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                  "tools": tool_ids, "source": source, "startup_protocol_sha256": sha((HERE / "startup-protocol.json").read_bytes()), "linked": sites, "runs": runs}, indent=2, sort_keys=True) + "\n")

if __name__ == "__main__":
    main()
