"""Trace two sequential ordinary PC99 blocking stall rounds on the same ELF."""

import argparse
from hashlib import sha256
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
STATUS = {"probe_stage": 8, "probe_status": 72, "probe_assertion_line": 4,
          "child_beat": 8, "resume_baseline": 8}


def sha(raw):
    """Identify exact evidence and executable bytes."""
    return sha256(raw).hexdigest()


def read(path):
    """Load a pinned structured input."""
    return json.loads(path.read_bytes())


def command(argv, work, env=ENV):
    """Run bundled tools within the bounded scratch build."""
    return subprocess.check_output(argv, cwd=work, env=env, timeout=90)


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
    for value, name in ((1, "two-rounds"), (0, "one-round")):
        obj, image = work / (name + ".o"), work / (name + ".elf")
        command(["/usr/bin/as", "--64", "--defsym", f"requested_suspend={value}", HERE / "probe.S", "-o", obj], work)
        command(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                 "-T", HERE / "probe.ld", "-o", image, obj, *objects], work)
        images[name] = image
    a, b = (images[name].read_bytes() for name in ("two-rounds", "one-round"))
    at = symbol(images["two-rounds"], "suspend_enabled")
    assert at == symbol(images["one-round"], "suspend_enabled")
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


def capture(args, tools, run, iso, config, user, kernel, mode):
    """Read both cores, physical barrier state, and ordinary user fixture statuses."""
    rc, cfg = run / "observe.rc", run / "pc99.bochsrc"
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, run).replace("count=1,", "count=2,"))
    state = ["cpu 0", "r", "sreg", "cpu 1", "r", "sreg", "cpu 0",
             f"xp /6wx {kernel['count_physical']:#x}"]
    def statuses(phase):
        """Read the independently decoded user lifecycle and heartbeat words."""
        return [f'writemem "{phase}-{key}.bin" {user[key]:#x} {size:#x}' for key, size in STATUS.items()]

    commands = [f"lbreak {user['before_first']:#x}", f"lbreak {user['setup_failed']:#x}"]
    for label, begin, start in (("first", 1, 3), ("second", 8, 9)):
        if label == "second":
            commands.append(f"lbreak {user['before_second']:#x}")
        commands.extend(("c", *state, *statuses("before-" + label), f"delete {begin}"))
        commands.extend(f"lbreak {kernel[key]:#x}" for key in ("dispatch", "receiver", "callback", "arrival"))
        commands.append(f"lbreak {user['after_' + label]:#x}")
        active = label == "first" or mode == "two-rounds"
        if active:
            commands.extend(("c", *state, f"delete {start}"))
        for _ in range(5 if active else 1):
            commands.extend(("c", *state))
        commands.extend(statuses("after-" + label))
        if label == "first":
            commands.extend(f"delete {i}" for i in range(start + 1, start + 5))
    commands.extend(("q", ""))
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
    reference = runpy.run_path(str(RT / "PC99-SMP-STALL-01/check.py"))
    vector = reference["source_scope"](args.source, protocol)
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
    kernel = reference["linked"](args.kernel, vector, load, symbol)
    runs = {}
    with TemporaryDirectory(prefix="pc99-smp-stall-") as temp:
        work = Path(temp)
        images = fixtures(work, args.source, compiler, env, options,
                          previous["kernel_settings"]["128"], load, symbol)
        for mode, image in images.items():
            root = work / mode
            root.mkdir()
            user = {name: symbol(image, name) for name in
                    (*STATUS, "before_first", "after_first", "before_second", "after_second",
                     "setup_failed", "child_loop", "child_pause", "child_next")}
            iso, ids = media["media"](root, args, tools, args.kernel, image)
            result = capture(args, tools, root, iso, boot["configuration"], user, kernel, mode)
            runs[mode] = {"media": ids, "user": user, **result}
            shutil.rmtree(root)
    record = {"protocol_sha256": sha(proto), "source": source, "vector": vector, "kernel": kernel,
              "tools_sha256": hashes, "runs": runs}
    args.raw.write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
