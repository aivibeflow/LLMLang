"""Trace an ordinary PC99 blocking remote stall on the existing exact SMP binary."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join, split
import shutil
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
ENV = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin"}
STATUS = {"probe_stage": 8, "probe_status": 56, "probe_assertion_line": 4, "child_ready": 8}


def sha(raw):
    """Identify exact evidence and executable bytes."""
    return sha256(raw).hexdigest()


def read(path):
    """Load a pinned structured input."""
    return json.loads(path.read_bytes())


def command(argv, work, env=ENV):
    """Run bundled tools within the bounded scratch build."""
    return subprocess.check_output(argv, cwd=work, env=env, timeout=90)


def source_scope(source, protocol):
    """Resolve exact source spellings for the ordinary blocking stall route."""
    files = {}
    for name, identity in protocol["source_blobs"].items():
        data = (source / name).read_bytes()
        assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == identity
        files[name] = data.decode()
    platform = files["include/plat/pc99/plat/machine.h"]
    vector = int(re.search(r"\bint_remote_call_ipi\s+=\s+(\d+),", platform)[1])
    assert f"INT_HANDLER_WITHOUT_ERR_CODE({vector:02x},0)" in files["src/arch/x86/64/traps.S"]
    assert "doRemoteStall(tcb->tcbAffinity);" in files["src/object/tcb.c"]
    assert "SMP_COND_STATEMENT(remoteTCBStall(" in files["src/object/tcb.c"]
    assert "__atomic_fetch_add(count, 1, __ATOMIC_ACQ_REL)" in files["src/smp/ipi.c"]
    assert "ipi_send_mask(CORE_IRQ_TO_IRQT(0, irq_remote_call_ipi), mask, true);" in files["src/smp/ipi.c"]
    assert "case IpiRemoteCall_Stall:\n            ipiStallCoreCallback(irqPath);" in files["src/arch/x86/smp/ipi.c"]
    assert "big_kernel_lock.node[getCurrentCPUIndex()].ipi = 0;" in files["src/arch/x86/smp/ipi.c"]
    return vector


def fixtures(work, source, compiler, env, options, prior_config, load, symbol):
    """Generate released headers only and build the two normal root fixtures."""
    build = work / "build"
    flags = [f"-D{key}={value}" for key, value in options.items()]
    flags.extend(("-DKernelMaxNumNodes=2", "-DKernelMaxNumBootinfoUntypedCaps=128",
                  "-DLibSel4UseThreadLocals=OFF", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON"))
    command([compiler["cmake"], "-S", source, "-B", build, "-G", "Ninja",
             "-C", source / "configs/X64_verified.cmake", *flags], work, env)
    command([compiler["ninja"], "-C", build, "-j2", "cmake_object_order_depends_target_sel4"], work, env)
    current = read(build / "gen_config/kernel/gen_config.json")
    assert current == prior_config
    row, = [row for row in read(build / "compile_commands.json") if row["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [arg for arg in split(row["command"]) if arg.startswith("-I")]
    flags = ["-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding", "-fno-builtin", "-fno-pic",
             "-fno-pie", "-fno-stack-protector", "-fno-asynchronous-unwind-tables", "-Werror", *includes,
             f"-ffile-prefix-map={source}=/sel4", f"-ffile-prefix-map={work}=/build",
             f"-ffile-prefix-map={HERE}=/fixture"]
    objects = []
    for name, original in (("probe", HERE / "probe.c"), ("bootinfo", row["file"])):
        artifact = work / (name + ".o")
        command(["/usr/bin/gcc", *flags, "-c", original, "-o", artifact], work)
        objects.append(artifact)
    images = {}
    for value, name in ((1, "suspend"), (0, "no-suspend")):
        obj, image = work / (name + ".o"), work / (name + ".elf")
        command(["/usr/bin/as", "--64", "--defsym", f"requested_suspend={value}", HERE / "probe.S", "-o", obj], work)
        command(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                 "-T", HERE / "probe.ld", "-o", image, obj, *objects], work)
        images[name] = image
    a, b = (images[name].read_bytes() for name in ("suspend", "no-suspend"))
    at = symbol(images["suspend"], "suspend_enabled")
    assert at == symbol(images["no-suspend"], "suspend_enabled")
    assert load(a, at, 8) == struct.pack("<Q", 1) and load(b, at, 8) == bytes(8)
    start = struct.unpack_from("<Q", a, 32)[0]
    width, count = struct.unpack_from("<HH", a, 54)
    assert width == 56
    for i in range(count):
        kind, _, _, addr, _, length, _, _ = struct.unpack_from("<II6Q", a, start + i * width)
        if kind == 1 and length:
            expected = load(a, addr, length)
            if addr <= at < addr + length:
                delta = at - addr
                expected = expected[:delta] + bytes(8) + expected[delta + 8:]
            assert load(b, addr, length) == expected
    shutil.rmtree(build)
    return images


def linked(kernel, vector, load, symbol):
    """Bind sites, relative xadd operand, and exact physical BKL barrier storage."""
    data = kernel.read_bytes()
    dispatch = symbol(kernel, "generic_ipi_send_mask")
    wait = symbol(kernel, "ipi_wait")
    receiver = symbol(kernel, f"int_{vector:02x}")
    callback = symbol(kernel, "ipiStallCoreCallback")
    idle = symbol(kernel, "idle_thread")
    scope = command(["/usr/bin/objdump", "-wd", "--disassemble=remoteTCBStall", kernel], kernel.parent).decode()
    assert re.search(rf"mov\s+\$0x1,%edx\n[a-f0-9]+:.*mov\s+\$0x{vector:x},%edi\n"
                     rf"[a-f0-9]+:.*call\s+{dispatch:x} <generic_ipi_send_mask>\n"
                     rf"[a-f0-9]+:.*call\s+{wait:x} <ipi_wait>$", scope, re.M)
    remote = command(["/usr/bin/objdump", "-wd", "--disassemble=handleRemoteCall", kernel], kernel.parent).decode()
    assert re.search(rf"call\s+{callback:x} <ipiStallCoreCallback>", remote)
    assert re.search(rf"jmp\s+{wait:x} <ipi_wait>", remote)
    listing = command(["/usr/bin/objdump", "-wd", "--disassemble=ipi_wait", kernel], kernel.parent).decode()
    pc, encoding, target = re.search(
        r"(?m)^([a-f0-9]+):\s+(f0 48 0f c1 0d [a-f0-9 ]+)\s+lock xadd.*# ([a-f0-9]+) <big_kernel_lock\+0x148>$",
        listing).groups()
    xadd, count_at = int(pc, 16), int(target, 16)
    op = bytes.fromhex(encoding)
    assert load(data, xadd, len(op)) == op and len(op) == 9
    assert xadd + len(op) + int.from_bytes(op[5:], "little", signed=True) == count_at
    wait_pc, jump_pc = (int(value, 16) for value in re.search(
        r"(?m)^([a-f0-9]+):\s+f3 90\s+pause\n[a-f0-9]+:.*cmp[^\n]+\n"
        r"([a-f0-9]+):\s+74 f5\s+je\s+[a-f0-9]+ <ipi_wait\+0x[0-9a-f]+>$", listing).groups())
    assert load(data, wait_pc, 2) == b"\xf3\x90" and load(data, jump_pc, 2) == b"\x74\xf5"
    assert f"{count_at + 8:x} <big_kernel_lock+0x150>" in listing
    assert f"{count_at + 16:x} <big_kernel_lock+0x158>" in listing
    assert load(data, receiver, 2) == b"\x6a\x00" and load(data, idle, 3) == bytes.fromhex("f4ebfd")
    phoff = struct.unpack_from("<Q", data, 32)[0]
    width, count = struct.unpack_from("<HH", data, 54)
    headers = [struct.unpack_from("<II6Q", data, phoff + i * width) for i in range(count)]
    base, phys = next((va, pa) for kind, _, _, va, pa, _, size, _ in headers
                      if kind == 1 and va <= count_at <= va + size - 24)
    return {"dispatch": dispatch, "receiver": receiver + 2, "callback": callback, "idle": idle,
            "arrival": xadd, "arrival_bytes": op.hex(), "count_virtual": count_at,
            "sender_wait_loop": [wait_pc, jump_pc],
            "count_physical": phys + count_at - base}


def capture(args, tools, run, iso, config, user, kernel, mode):
    """Read both cores, physical barrier state, and ordinary user fixture statuses."""
    rc, cfg = run / "observe.rc", run / "pc99.bochsrc"
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, run).replace("count=1,", "count=2,"))
    state = ["cpu 0", "r", "sreg", "cpu 1", "r", "sreg", "cpu 0",
             f"xp /6wx {kernel['count_physical']:#x}"]
    status = {
        phase: [f'writemem "{phase}-{key}.bin" {user[key]:#x} {size:#x}' for key, size in STATUS.items()]
        for phase in ("before", "after")
    }
    commands = [f"lbreak {user['before_suspend']:#x}", f"lbreak {user['setup_failed']:#x}",
                "c", *state, *status["before"], "delete 1"]
    commands.extend(f"lbreak {kernel[key]:#x}" for key in ("dispatch", "receiver", "callback", "arrival"))
    commands.append(f"lbreak {user['after_suspend']:#x}")
    if mode == "suspend":
        # A later ordinary non-blocking reschedule has the same generic sender entry.
        commands.extend(("c", *state, "delete 3"))
    for _ in range(5 if mode == "suspend" else 1):
        commands.extend(("c", *state))
    commands.extend((*status["after"], "q", ""))
    rc.write_text("\n".join(commands))
    env = ENV | {"BXSHARE": str(args.bochs / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    driver = [tools["script"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"]
    try:
        reply = subprocess.run(driver, cwd=run, env=env, input="", text=True, capture_output=True, timeout=95)
    except subprocess.TimeoutExpired as error:
        raise RuntimeError(error.stdout.decode(errors="replace")[-9000:]) from error
    assert reply.returncode == 0 and not reply.stderr, reply.stdout[-6500:]
    serial = (run / "serial.log").read_text()
    nodes = [[int(node), int(apic)] for node, apic in
             re.findall(r"Starting node #(\d+) with APIC ID (\d+)", serial)]
    assert nodes == [[0, 0], [1, 1]] and "Booting all finished, dropped to user space" in serial
    trace = [line for line in reply.stdout.splitlines()
             if re.match(r"^\([01]\) Breakpoint|^CPU[01]:$|^(?:rdi|rsi|rdx|rip|r15|cs):|^0x[0-9a-f]+ <bogus", line)]
    return {"trace": trace, "statuses": {p.stem: p.read_bytes().hex() for p in sorted(run.glob("*.bin"))},
            "nodes": nodes}


def main():
    """Reuse the exact prior ELF and construct both ordinary user runs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "tree", "build_tools", "grub_tools", "bochs", "kernel"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    args.bochs_tools = args.bochs
    proto = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(proto)
    assert sha(args.kernel.read_bytes()) == protocol["kernel_sha256"]
    for rel, expected in protocol["inputs"].items():
        assert sha((RT / rel).read_bytes()) == expected, rel
    dirs = ("PC99-SMP-STARTUP-01", "SEL4-X64-BUILD-SCOPE-01", "SEL4-X64-BOCHS-BOOT-01",
            "PC99-TWO-READY-QUEUE-01", "SEL4-X64-YIELD-DISPATCH-01", "SEL4-X64-BOCHS-YIELD-01")
    smp, build, boot, media, elf, users = (runpy.run_path(str(RT / name / "check.py")) for name in dirs)
    source = smp["check_source"](args.source, args.tree, build)
    assert source["tree_sha256"] == protocol["tree_sha256"]
    vector = source_scope(args.source, protocol)
    baseline = read(RT / "PC99-SMP-STARTUP-01/evidence.json")
    previous = read(RT / "PC99-SMP-RESCHEDULE-01/raw-observation.json")
    assert previous["runs"]["remote"]["media"]["kernel"] == protocol["kernel_sha256"]
    compiler, env, versions = build["tools"](args.build_tools)
    assert versions == baseline["build_tools"]
    options = read(RT / "PC99-SMP-STARTUP-01/protocol.json")["build_flags"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump", "script")})
    tools.update({"bochs-bin": args.bochs / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    hashes = {p.name: sha(p.read_bytes()) for p in (*tools.values(), *plugins)}
    assert all(previous["tools_sha256"][name] == identity for name, identity in hashes.items())
    symbol, load = users["symbol"], elf["loaded_bytes"]
    kernel = linked(args.kernel, vector, load, symbol)
    runs = {}
    with TemporaryDirectory(prefix="pc99-smp-stall-") as temp:
        work = Path(temp)
        images = fixtures(work, args.source, compiler, env, options,
                          previous["kernel_settings"]["128"], load, symbol)
        for mode, image in images.items():
            root = work / mode
            root.mkdir()
            user = {name: symbol(image, name) for name in
                    (*STATUS, "before_suspend", "after_suspend", "setup_failed", "child_loop")}
            iso, ids = media["media"](root, args, tools, args.kernel, image)
            result = capture(args, tools, root, iso, boot["configuration"], user, kernel, mode)
            runs[mode] = {"media": ids, "user": user, **result}
            shutil.rmtree(root)
    record = {"protocol_sha256": sha(proto), "source": source, "vector": vector, "kernel": kernel,
              "tools_sha256": hashes, "runs": runs}
    args.raw.write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
