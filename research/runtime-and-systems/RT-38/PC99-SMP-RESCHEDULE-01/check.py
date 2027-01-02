"""Measure a normal cross-core TCB_Resume through the exact PC99 reschedule vector."""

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
SMP = RT / "PC99-SMP-STARTUP-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
MEDIA = RT / "PC99-TWO-READY-QUEUE-01"
YIELD = RT / "SEL4-X64-BOCHS-YIELD-01"
ELF = RT / "SEL4-X64-YIELD-DISPATCH-01"
ENV = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin"}
STATUS = {"probe_stage": 8, "probe_status": 48, "ram_untypeds": 8, "tcb_sized_ram_untypeds": 8,
          "probe_assertion_line": 4}


def sha(data):
    """Identify exact archived, executable and observed bytes."""
    return sha256(data).hexdigest()


def get(path):
    """Read registered inputs and receipts."""
    return json.loads(path.read_bytes())


def command(args, *, cwd, env=ENV):
    """Execute a bounded build command with the pinned tool environment."""
    return subprocess.check_output(args, cwd=cwd, env=env, timeout=100)


def source_scope(source, protocol):
    """Read the pinned source arguments and expected normal reschedule route."""
    snapshots = {}
    for path, expected in protocol["source_blobs"].items():
        file = (source / path).read_bytes()
        assert sha1(f"blob {len(file)}\0".encode() + file).hexdigest() == expected
        snapshots[path] = file.decode()
    machine = snapshots["include/plat/pc99/plat/machine.h"]
    vector = int(re.search(r"\bint_reschedule_ipi\s+=\s+(\d+),", machine)[1])
    assert f"INT_HANDLER_WITHOUT_ERR_CODE({vector:02x},0)" in snapshots["src/arch/x86/64/traps.S"]
    assert "ARCH_NODE_STATE(ipiReschedulePending) |= BIT(tcb->tcbAffinity);" in snapshots["src/object/tcb.c"]
    assert "doMaskReschedule(ARCH_NODE_STATE(ipiReschedulePending));" in snapshots["src/kernel/thread.c"]
    assert "ipi_send_mask(CORE_IRQ_TO_IRQT(0, irq_reschedule_ipi), mask, false);" in snapshots["src/smp/ipi.c"]
    assert "generic_ipi_send_mask(interrupt_ipi, mask, isBlocking);" in snapshots["src/arch/x86/smp/ipi.c"]
    return vector


def build_configuration(work, source, compiler, env, baseline, capacity, flags):
    """Generate exact libsel4 headers and the separately admitted stock-capacity variant."""
    build = work / "build"
    config_flags = [f"-D{name}={value}" for name, value in flags.items()]
    config_flags.extend(("-DKernelMaxNumNodes=2", f"-DKernelMaxNumBootinfoUntypedCaps={capacity}",
                         "-DLibSel4UseThreadLocals=OFF", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
                         f"-DCMAKE_C_FLAGS=-ffile-prefix-map={work}=/pc99-smp-reschedule"))
    command([compiler["cmake"], "-S", source, "-B", build, "-G", "Ninja",
             "-C", source / "configs/X64_verified.cmake", *config_flags], cwd=work, env=env)
    targets = ["kernel.elf"] if capacity == 128 else []
    command([compiler["ninja"], "-C", build, "-j2", *targets, "cmake_object_order_depends_target_sel4"], cwd=work, env=env)
    config = get(build / "gen_config/kernel/gen_config.json")
    assert baseline["MAX_NUM_BOOTINFO_UNTYPED_CAPS"] == "50"
    assert config == baseline | {"MAX_NUM_BOOTINFO_UNTYPED_CAPS": str(capacity)}
    return build, config


def fixture(work, build, source, elf, symbol, capacity):
    """Compile normal user tasks with the same ABI and one differing affinity word."""
    row, = [row for row in get(build / "compile_commands.json") if row["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [part for part in split(row["command"]) if part.startswith("-I")]
    flags = ["-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding", "-fno-builtin", "-fno-pic",
             "-fno-pie", "-fno-stack-protector", "-fno-asynchronous-unwind-tables", "-Werror", *includes,
             f"-ffile-prefix-map={source}=/sel4", f"-ffile-prefix-map={work}=/build",
             f"-ffile-prefix-map={HERE}=/fixture"]
    objects = []
    for file, name in ((HERE / "probe.c", "probe"), (row["file"], "bootinfo")):
        obj = work / (name + ".o")
        command(["/usr/bin/gcc", *flags, "-c", file, "-o", obj], cwd=work)
        objects.append(obj)
    images = {}
    choices = (("remote", 1), ("local", 0)) if capacity == 128 else (("original", 1),)
    for name, index in choices:
        image, obj = work / (name + ".elf"), work / (name + ".o")
        command(["/usr/bin/as", "--64", "--defsym", f"requested_cpu={index}", HERE / "probe.S", "-o", obj], cwd=work)
        command(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                 "-T", HERE / "probe.ld", "-o", image, obj, *objects], cwd=work)
        assert elf["loaded_bytes"](image.read_bytes(), symbol(image, "target_cpu"), 8) == struct.pack("<Q", index)
        images[name] = image
    if capacity == 128:
        remote, local = images["remote"].read_bytes(), images["local"].read_bytes()
        hdr = struct.unpack_from("<Q", remote, 32)[0]
        hdr_size, hdr_count = struct.unpack_from("<HH", remote, 54)
        assert hdr_size == 56
        position = symbol(images["remote"], "target_cpu")
        assert position == symbol(images["local"], "target_cpu")
        for i in range(hdr_count):
            kind, _, _, va, _, size, _, _ = struct.unpack_from("<II6Q", remote, hdr + hdr_size * i)
            if kind == 1 and size:
                expected = elf["loaded_bytes"](remote, va, size)
                if va <= position < va + size:
                    delta = position - va
                    expected = expected[:delta] + bytes(8) + expected[delta + 8:]
                assert elf["loaded_bytes"](local, va, size) == expected
    return images


def endpoints(kernel, vector, elf, symbol):
    """Bind the normal sender and receiver checkpoints to the exact linked instructions."""
    raw = kernel.read_bytes()
    dispatch = symbol(kernel, "generic_ipi_send_mask")
    entry = symbol(kernel, f"int_{vector:02x}")
    idle = symbol(kernel, "idle_thread")
    listing = command(["/usr/bin/objdump", "-wd", "--disassemble=schedule", kernel],
                      cwd=kernel.parent).decode()
    # The release build inlines doMaskReschedule into the actual schedule path.
    branch = re.search(r"(?m)^[a-f0-9]+:.*and\s+0x8\(%rax\),%rsi\n"
                       r"([a-f0-9]+):\s+(75 [0-9a-f]{2})\s+jne\s+([a-f0-9]+) <schedule\+0x[0-9a-f]+>$", listing)
    mask = int(branch[1], 16)
    raw_branch = bytes.fromhex(branch[2])
    target = int(branch[3], 16)
    assert elf["loaded_bytes"](raw, mask, 2) == raw_branch
    assert mask + 2 + int.from_bytes(raw_branch[1:], "little", signed=True) == target
    assert re.search(rf"(?m)^{target:x}:.*xor\s+%edx,%edx\n"
                     rf"[a-f0-9]+:.*mov\s+\$0x{vector:x},%edi\n"
                     rf"[a-f0-9]+:.*call\s+{dispatch:x} <generic_ipi_send_mask>$", listing)
    assert elf["loaded_bytes"](raw, entry, 2) == b"\x6a\x00"
    assert elf["loaded_bytes"](raw, idle, 3) == bytes.fromhex("f4ebfd")
    return {"mask": mask, "dispatch": dispatch, "receiver": entry + 2, "ap_idle": idle}


def monitor(args, tools, root, iso, bochs, symbols, kernel_sites, mode):
    """Observe the genuine Resume sequence with two vCPUs and no guest writes."""
    cfg, rc = root / "pc99.bochsrc", root / "observe.rc"
    config = bochs["configuration"](tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, root)
    assert config.count("count=1,") == 1
    cfg.write_text(config.replace("count=1,", "count=2,"))
    # The core owning a breakpoint need not be the selected register view.
    snap = ["cpu 0", "r", "sreg", "cpu 1", "r", "sreg", "cpu 0"]
    reads = [f'writemem "before-{name}.bin" {symbols[name]:#x} {size:#x}' for name, size in STATUS.items()]
    commands = [f"lbreak {symbols['_start']:#x}", "c", *snap, 'writemem "bootinfo.bin" rdi 0x1000',
                "delete 1", f"lbreak {symbols['setup_failed']:#x}", f"lbreak {symbols['before_resume']:#x}",
                "c", *snap, *reads]
    if mode != "original":
        commands.extend(("delete 3", f"lbreak {kernel_sites['mask']:#x}", "c", *snap, "delete 4"))
        commands.extend(f"lbreak {kernel_sites[name]:#x}" for name in ("dispatch", "receiver"))
        commands.extend(f"lbreak {symbols[name]:#x}" for name in ("after_resume", "child_marker"))
        if mode == "remote":
            commands.extend(("c", *snap))
        # The sender dispatch and receiver arrival are both observed before the run finishes.
        # Root and child user completions can arrive in either order.
        repeats = 3 if mode == "remote" else 1
        for _ in range(repeats):
            commands.extend(("c", *snap))
        # The raw after-Resume receipt lies in the shared address space whichever user TCB stopped last.
        commands.extend(f'writemem "after-{name}.bin" {symbols[name]:#x} {size:#x}' for name, size in STATUS.items())
    rc.write_text("\n".join([*commands, "q", ""]))
    env = ENV | {"BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    driver = [tools["script"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"]
    try:
        reply = subprocess.run(driver, cwd=root, env=env, input="", text=True, capture_output=True, timeout=95)
    except subprocess.TimeoutExpired as error:
        trace = error.stdout.decode(errors="replace")
        stops = [line for line in trace.splitlines()
                 if re.match(r"^\([01]\) Breakpoint|^CPU[01]:$|^(?:rdi|rsi|rdx|rip|r15|cs):", line)]
        raise RuntimeError(f"{mode}: debugger did not reach all programmed stops:\n" + "\n".join(stops)) from error
    assert reply.returncode == 0 and not reply.stderr, (reply.stderr, reply.stdout[-6000:])
    serial = (root / "serial.log").read_text()
    assert "Booting all finished, dropped to user space" in serial
    nodes = [[int(node), int(apic)] for node, apic in
             re.findall(r"Starting node #(\d+) with APIC ID (\d+)", serial)]
    assert nodes == [[0, 0], [1, 1]], nodes
    registers = [line for line in reply.stdout.splitlines()
                 if re.match(r"^\([01]\) Breakpoint|^CPU[01]:$|^(?:rdi|rsi|rdx|rip|r15|cs):", line)]
    return {"trace": registers, "nodes": nodes,
            "raw": {p.stem: p.read_bytes().hex() for p in sorted(root.glob("*.bin"))}}


def main():
    """Rebuild one stock alternate profile, and separately evaluate the exact earlier binary."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "tree", "build_tools", "grub_tools", "bochs_tools", "original"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    proto_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(proto_raw)
    assert sha(args.original.read_bytes()) == protocol["original_smp_elf_sha256"]
    for path, expected in protocol["inputs"].items():
        assert sha((RT / path).read_bytes()) == expected, path
    smp, build, boot, media, elf, user = (runpy.run_path(str(path / "check.py"))
                                         for path in (SMP, BUILD, BOOT, MEDIA, ELF, YIELD))
    sources = smp["check_source"](args.source, args.tree, build)
    assert sources["tree_sha256"] == protocol["source_tree_sha256"]
    vector = source_scope(args.source, protocol)
    baseline = get(SMP / "evidence.json")
    build_baseline = baseline["results"]["smp"]["build"]
    compiler, env, versions = build["tools"](args.build_tools)
    assert versions == baseline["build_tools"]
    options = get(SMP / "protocol.json")["build_flags"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump", "script")})
    tools.update({"bochs-bin": args.bochs_tools / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    hashes = {path.name: sha(path.read_bytes()) for path in (*tools.values(), *plugins)}
    assert all(baseline["tools_sha256"][name] == value for name, value in hashes.items()
               if name not in ("nm", "objdump"))
    configs, runs = {}, {}
    with TemporaryDirectory(prefix="pc99-smp-resume-") as temp:
        root = Path(temp)
        for capacity in (50, 128):
            work = root / str(capacity)
            work.mkdir()
            generated, config = build_configuration(work, args.source, compiler, env, build_baseline["generated_config"],
                                                    capacity, options)
            configs[str(capacity)] = config
            images = fixture(work, generated, args.source, elf, user["symbol"], capacity)
            kernel = args.original if capacity == 50 else work / "kernel.elf"
            if capacity == 128:
                shutil.move(generated / "kernel.elf", kernel)
            shutil.rmtree(generated)
            for mode, image in images.items():
                run = work / mode
                run.mkdir()
                sites = {} if mode == "original" else endpoints(kernel, vector, elf, user["symbol"])
                symbols = {name: user["symbol"](image, name) for name in
                           (*STATUS, "_start", "setup_failed", "before_resume", "after_resume", "child_marker", "bootinfo_layout")}
                bootinfo_layout = elf["loaded_bytes"](image.read_bytes(), symbols["bootinfo_layout"], 64).hex()
                iso, ids = media["media"](run, args, tools, kernel, image)
                traces = monitor(args, tools, run, iso, boot, symbols, sites, mode)
                runs[mode] = {"media": ids, "kernel_sites": sites, "user_symbols": symbols,
                              "bootinfo_layout": bootinfo_layout, **traces}
                shutil.rmtree(run)
    result = {"protocol_sha256": sha(proto_raw), "kernel_settings": configs, "source": sources,
              "tools_sha256": hashes, "vector": vector, "runs": runs}
    args.raw.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
