"""Rebuild the ordinary two-thread fixture and collect read-only PC99 observations."""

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
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
DISPATCH = RT / "SEL4-X64-YIELD-DISPATCH-01"
YIELD = RT / "SEL4-X64-BOCHS-YIELD-01"
DEFAULT = "SEL4-X64-XSAVE-BOOT-01/default-configuration.json"
ENV = {"LC_ALL": "C", "PATH": "/usr/bin:/bin", "TZ": "UTC"}
BANK = {"ksReadyQueues": 4096, "ksReadyQueuesL1Bitmap": 8, "ksReadyQueuesL2Bitmap": 32,
        "ksCurThread": 8, "ksCurDomain": 8, "ksSchedulerAction": 8}
CHECKS = {"probe_stage": 8, "probe_status": 40, "probe_assertion_line": 4,
          "ram_untypeds": 8, "tcb_sized_ram_untypeds": 8, "child_cap": 8}


def load(path):
    """Read a protocol or structured evidence file."""
    return json.loads(path.read_bytes())


def sha(data):
    """Identify exact fixture, media, executable or dependency bytes."""
    return sha256(data).hexdigest()


def execute(command, cwd, env=ENV):
    """Run an exact local build or media command and keep its output."""
    return subprocess.check_output(command, cwd=cwd, env=env, timeout=90)


def configurations(work, source, commands, env, capacity, pinned):
    """Build only the supported kernel/profile or generated ABI prerequisites."""
    build = work / "build"
    options = ["-DKernelFastpath=OFF", f"-DKernelMaxNumBootinfoUntypedCaps={capacity}",
               "-DLibSel4UseThreadLocals=OFF", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
               f"-DCMAKE_C_FLAGS=-ffile-prefix-map={work}=/rt38-fixture"]
    execute([commands["cmake"], "-S", source, "-B", build, "-G", "Ninja",
             "-C", source / "configs/X64_verified.cmake", *options], work, env)
    targets = ["kernel.elf"] if capacity == 128 else []
    execute([commands["ninja"], "-C", build, "-j2", *targets, "cmake_object_order_depends_target_sel4"], work, env)
    actual = load(build / "gen_config/kernel/gen_config.json")
    assert actual == pinned | {"FASTPATH": False, "MAX_NUM_BOOTINFO_UNTYPED_CAPS": str(capacity)}
    return build, actual


def fixtures(work, build, source, dispatch, symbol):
    """Compile the benign user task using generated libsel4 interfaces."""
    row, = [item for item in load(build / "compile_commands.json")
            if item["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [arg for arg in split(row["command"]) if arg.startswith("-I")]
    common = ["/usr/bin/gcc", "-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding",
              "-fno-builtin", "-fno-pic", "-fno-pie", "-fno-stack-protector",
              "-fno-asynchronous-unwind-tables", "-Werror", *includes,
              f"-ffile-prefix-map={source}=/sel4", f"-ffile-prefix-map={work}=/build",
              f"-ffile-prefix-map={HERE}=/fixture"]
    for file, name in ((HERE / "probe.c", "probe"), (row["file"], "bootinfo")):
        execute([*common, "-c", file, "-o", work / (name + ".o")], work)
    images = {}
    for variant, skip in (("yield", 0), ("no-op", 1)):
        obj, image = work / (variant + ".o"), work / (variant + ".elf")
        execute(["/usr/bin/as", "--64", "--defsym", f"skip_root_yield={skip}", "--defsym", "yield_id=-7",
                 HERE / "probe.S", "-o", obj], work)
        execute(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                 "-T", HERE / "probe.ld", "-o", image, obj, work / "probe.o", work / "bootinfo.o"], work)
        images[variant] = image
    positive, noop = (images[name] for name in ("yield", "no-op"))
    code = dispatch["loaded_bytes"]
    position = symbol(positive, "root_yield")
    assert position == symbol(noop, "root_yield")
    assert code(positive.read_bytes(), position, 2) == b"\x0f\x05"
    assert code(noop.read_bytes(), position, 2) == b"\x66\x90"
    # Both PT_LOAD file-backed bytes are identical outside the two-byte instruction.
    view = positive.read_bytes()
    offset = struct.unpack_from("<Q", view, 32)[0]
    size, count = struct.unpack_from("<HH", view, 54)
    for entry in range(count):
        kind, _, _, vaddr, _, length, _, _ = struct.unpack_from("<II6Q", view, offset + entry * size)
        if kind == 1 and length:
            original = code(view, vaddr, length)
            expected = original
            if vaddr <= position < vaddr + length:
                i = position - vaddr
                expected = original[:i] + b"\x66\x90" + original[i + 2:]
            assert code(noop.read_bytes(), vaddr, length) == expected
    return images


def media(root, args, tools, kernel, image):
    """Make GRUB media and independently extract the exact kernel and user module."""
    boot = root / "iso-tree/boot"
    (boot / "grub").mkdir(parents=True)
    shutil.copyfile(kernel, boot / "kernel.elf")
    module = boot / "probe.elf"
    shutil.copyfile(image, module)
    with module.open("r+b") as file:
        file.truncate(12 * 1024**2)
    env = ENV | {"LD_LIBRARY_PATH": str(args.grub_tools / "usr/lib/x86_64-linux-gnu")}
    execute([tools["grub-mkimage"], "-O", "i386-pc-eltorito", "-d", args.grub_tools / "usr/lib/grub/i386-pc",
             "-p", "/boot/grub", "-o", boot / "grub/core.img", "-c", GRUB / "early.cfg", "biosdisk",
             "iso9660", "multiboot2", "serial", "terminal", "echo", "boot"], root, env)
    raw = execute([tools["genisoimage"], "-quiet", "-b", "boot/grub/core.img", "-no-emul-boot",
                   "-boot-load-size", "4", "-boot-info-table", "-r", root / "iso-tree"], root, env)
    iso = root / "pc99.iso"
    with iso.open("wb") as fd:
        for at in range(0, len(raw), 8192):
            data = raw[at:at + 8192]
            if any(data):
                fd.write(data)
            else:
                fd.seek(len(data), 1)
        fd.truncate(len(raw))
    for name, data in (("kernel.elf", kernel.read_bytes()), ("probe.elf", module.read_bytes())):
        assert execute([tools["isoinfo"], "-R", "-i", iso, "-x", f"/boot/{name}"], root, env) == data
    assert module.read_bytes().startswith(image.read_bytes())
    assert not any(module.read_bytes()[image.stat().st_size:])
    return iso, {"image": sha(image.read_bytes()), "kernel": sha(kernel.read_bytes()),
                 "iso": sha(raw), "module": sha(module.read_bytes()),
                 "grub_core": sha((boot / "grub/core.img").read_bytes())}


def linked_scope(kernel, dispatch):
    """Locate exact call sites, linked bank bounds and TCB fields in the new ELF."""
    symbols = {name: (int(at, 16), int(size, 16)) for at, size, name in
               re.findall(r"(?m)^([0-9a-f]+) ([0-9a-f]+) \w (\w+)$",
                          execute(["/usr/bin/nm", "-S", kernel], kernel.parent).decode())}
    extents = (16 * 4096, 16 * 8, 16 * 32, 8, 8, 8)
    assert [symbols[name][1] for name in BANK] == list(extents)
    facts = dispatch["linked_dispatch"](kernel, kernel.read_bytes(), -7)
    calls = facts["calls"]
    sites = {"before-dequeue": calls["tcbSchedDequeue"]["site"], "before-append": calls["tcbSchedAppend"]["site"],
             "before-schedule": calls["schedule"]["site"], "switch-to-thread": symbols["switchToThread"][0],
             "after-schedule": calls["activateThread"]["site"]}
    patterns = {"tcbSchedAppend": [r"mov\s+0x308\(%rdi\),%rdi", r"mov\s+0x348\(%rax\),%r10",
                                  r"mov\s+0x358\(%rax\),%r9", r"mov\s+%rcx,0x380\(%rax\)",
                                  r"mov\s+%rax,0x378\(%rcx\)"],
                "schedule": [r"mov\s+0x300\(%rdx\),%rax"],
                "chooseThread": [r"jmp\s+[0-9a-f]+ <switchToThread>"],
                "switchToThread": [r"call\s+[0-9a-f]+ <tcbSchedDequeue>"]}
    for name, checks in patterns.items():
        listing = execute(["/usr/bin/objdump", f"--disassemble={name}", kernel], kernel.parent).decode()
        assert all(re.search(pattern, listing) for pattern in checks)
    return {name: symbols[name] for name in BANK}, sites


def observe(args, tools, boot, dispatch, symbol, root, kernel, image, mode):
    """Capture ordered user/ring-0 breakpoints and raw memory without guest writes."""
    iso, identities = media(root, args, tools, kernel, image)
    names = ("_start", "setup_failed", "root_yield", "root_return", "child_entry", "child_yield", "bootinfo_layout")
    user_symbols = {name: symbol(image, name) for name in (*names, *CHECKS)}
    addresses, sites = ({}, {}) if mode == "refusal" else linked_scope(kernel, dispatch)
    labels = ["_start", "setup_failed" if mode == "refusal" else "root_yield"]
    commands = [*(f"lbreak {user_symbols[name]:#x}" for name in labels),
                "c", "r", "sreg", 'writemem "bootinfo.bin" rdi 0x1000', "delete 1", "c", "r", "sreg"]
    commands.extend(f'writemem "{name}.bin" {user_symbols[name]:#x} {size:#x}' for name, size in CHECKS.items())
    if mode != "refusal":
        commands.extend(f"lbreak {at:#x}" for at in sites.values())
        if mode == "yield":
            for name in sites:
                commands.extend(("c", "r", "sreg"))
                commands.extend(f'writemem "{name}-{field}.bin" {addresses[field][0]:#x} {size:#x}'
                                for field, size in BANK.items())
                if name in ("before-dequeue", "switch-to-thread"):
                    commands.append(f'writemem "{name}-tcb.bin" rdi+0x300 0x88')
            commands.extend(f"delete {i}" for i in range(3, 8))
            labels.extend(sites)
        endings = ["child_entry", "child_yield", "root_return"] if mode == "yield" else ["root_return"]
        for name in endings:
            commands.append(f"lbreak {user_symbols[name]:#x}")
        for _ in endings:
            commands.extend(("c", "r", "sreg"))
        labels.extend(endings)
    config, script = root / "pc99.cfg", root / "observe.rc"
    make_config = boot["configuration"]
    config.write_text(make_config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, root))
    identities["bochs_config"] = sha(make_config(Path("BIOS"), Path("VGA"), Path("CD"), Path("RUN")).encode())
    script.write_text("\n".join([*commands, "q", ""]))
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(config), "-debugger", "-rc", str(script)]
    env = ENV | {"TERM": "xterm", "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    reply = subprocess.run([tools["script"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"], cwd=root,
                           env=env, input="", text=True, capture_output=True, timeout=110)
    assert reply.returncode == 0 and not reply.stderr, (reply.returncode, reply.stdout[-5000:], reply.stderr)
    registers = [line for line in reply.stdout.splitlines()
                 if re.match(r"^\(0\) Breakpoint|^(?:rdi|rip|r15|cs):", line)]
    return {"labels": labels, "sites": sites, "lines": registers,
            "raw": {p.stem: p.read_bytes().hex() for p in sorted(root.glob("*.bin"))},
            "user_symbols": user_symbols, "addresses": addresses, "sha256": identities,
            "bootinfo_layout": dispatch["loaded_bytes"](image.read_bytes(), user_symbols["bootinfo_layout"], 64).hex()}


def main():
    """Check all pins, reproduce both original runs and repeat the alternate FIFO observation."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools", "original_images"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    protocol, capacity = (load(HERE / name) for name in ("protocol.json", "capacity-protocol.json"))
    assert sha((HERE / "protocol.json").read_bytes()) == capacity["original_protocol_sha256"]
    for path, identity in protocol["inputs"].items():
        actual = (RT / path).read_bytes()
        assert sha(actual) == identity, path
    default_path = RT / DEFAULT
    for path in (default_path, YIELD / "check.py"):
        tracked_path = path.relative_to(RT.parents[2])
        pinned_data = execute(["/usr/bin/git", "show", f"{protocol['baseline']}:{tracked_path}"], RT)
        assert path.read_bytes() == pinned_data
    default_raw = default_path.read_bytes()
    pinned = json.loads(default_raw)
    build, boot, dispatch, yield_fixture = (runpy.run_path(str(path / "check.py"))
                                          for path in (BUILD, BOOT, DISPATCH, YIELD))
    commands, env, versions = build["tools"](args.build_tools)
    prior_build = load(BUILD / "evidence.json")
    assert versions == prior_build["tools"]
    toolpaths = [*(args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")),
                 args.bochs_tools / "usr/bin/bochs-bin", args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 args.bochs_tools / "usr/share/vgabios/vgabios.bin",
                 *sorted((args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("*.so.0.0.0")),
                 *(Path("/usr/bin") / name for name in ("script", "as", "ld"))]
    tools = {path.name: path for path in toolpaths}
    tool_hashes = {name: sha(path.read_bytes()) for name, path in tools.items()}
    known = load(BOOT / "evidence.json")["tool_artifacts"] | {"ld": prior_build["tools"]["ld"]["sha256"]}
    assert tool_hashes.keys() <= known.keys()
    assert all(known[name] == identity for name, identity in tool_hashes.items())
    results, configs = {}, {}
    with TemporaryDirectory(prefix="rt38-two-ready-") as temp:
        root = Path(temp)
        source, files = build["checked_source"](args.archive, args.tree, root)
        for label, identity in (protocol["source_blobs"] | capacity["source_git_blobs"]).items():
            data = (source / label).read_bytes()
            assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == identity
        for limit in (50, 128):
            work = root / f"capacity{limit}"
            work.mkdir()
            generated, config = configurations(work, source, commands, env, limit, pinned)
            configs[str(limit)] = config
            images = fixtures(work, generated, source, dispatch, yield_fixture["symbol"])
            if limit == 50:
                jobs = []
                for name in protocol["profiles"]:
                    kernel = args.original_images / (name + ".elf")
                    assert sha(kernel.read_bytes()) == prior_build["profiles"][name]["elf_sha256"]
                    jobs.append((name, kernel, images["yield"], "refusal"))
            else:
                kernel = generated / "kernel.elf"
                jobs = [("capacity128-yield", kernel, images["yield"], "yield"),
                        ("capacity128-no-op", kernel, images["no-op"], "no-op"),
                        ("capacity128-repeat", kernel, images["yield"], "yield")]
            for name, kernel, image, mode in jobs:
                run = work / name
                run.mkdir()
                results[name] = observe(args, tools, boot, dispatch, yield_fixture["symbol"],
                                        run, kernel, image, mode)
    record = {"configs": configs, "default_configuration_sha256": sha(default_raw), "source_files": files,
              "tool_artifacts": tool_hashes, "runs": results}
    args.raw.write_text(json.dumps(record, indent=2) + "\n")
    print(f"Collected {len(results)} exact hosted runs at {args.raw}")


if __name__ == "__main__":
    main()
