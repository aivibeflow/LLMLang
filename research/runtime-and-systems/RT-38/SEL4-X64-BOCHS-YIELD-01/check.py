"""Observe entry and return for the existing seL4_Yield syscall on exact PC99 images."""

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
from xml.etree import ElementTree

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "8e56c4b1868c2d12cc3ea59edb40cf824d22fb34"
RT = HERE.parent
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
MARKER = 0x4C4C4D4C50433939
USER_STACK = 0x400FF0


def sha(data):
    """Identify exact interpreter, probe, and build input bytes."""
    return sha256(data).hexdigest()


def exact(path):
    """Read immutable LLMLang research evidence and helpers."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert path.read_bytes() == data
    return data


def abi(source, build):
    """Compare the API's named Yield number and inline assembly with the generated kernel route."""
    source_paths = ["libsel4/include/api/syscall.xml", "tools/syscall_header_gen.py",
                    "libsel4/sel4_arch_include/x86_64/sel4/sel4_arch/syscalls_syscall.h",
                    "src/arch/x86/c_traps.c", "src/api/syscall.c"]
    texts = {path: (source / path).read_bytes() for path in source_paths}
    xml = ElementTree.fromstring(texts[source_paths[0]])
    master = [row.attrib["name"] for row in xml.findall("./api-master/config/syscall")]
    number = -1 - master.index("Yield")
    candidate = texts[source_paths[2]].decode()
    inline, = re.findall(r"static inline void x64_sys_null\(seL4_Word sys\)\n\{([^}]+)\}", candidate)
    assert all(part in inline for part in ('"movq   %%rsp, %%rbx', '"syscall', '"movq   %%rbx, %%rsp', '"d"(sys)'))
    generated, = [path for path in build.rglob("syscall.h") if "SysYield" in path.read_text()]
    enum = re.search(r"\bSysYield\s*=\s*(-?\d+)", generated.read_text())
    config = json.loads((build / "gen_config/kernel/gen_config.json").read_text())
    assert enum and int(enum[1]) == number == -7
    assert config["SYSCALL"] is True and config["KERNEL_MCS"] is False
    assert "case SysYield:" in texts[source_paths[-1]].decode() and "handleYield();" in texts[source_paths[-1]].decode()
    return number, {"source_sha256": {path: sha(data) for path, data in texts.items()},
                    "generated_syscall_header_sha256": sha(generated.read_bytes()),
                    "generated_number": number, "mechanism": "syscall", "mcs": False}


def symbol(binary, name):
    """Resolve an exact symbol in a rebuilt ELF."""
    output = subprocess.check_output(["/usr/bin/nm", "-n", binary], text=True)
    match, = re.findall(rf"^([0-9a-f]+) \w {re.escape(name)}$", output, re.MULTILINE)
    return int(match, 16)


def media(boot, args, tools, root, kernel, number, skip):
    """Replace the inert probe by the ABI test while preserving the previous GRUB setup."""
    iso, prior = boot["make_iso"](args.grub_tools, tools, root, kernel, False)
    stage = root / "iso-tree"
    probe = stage / "boot/probe.elf"
    env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin",
           "LD_LIBRARY_PATH": str(args.grub_tools / "usr/lib/x86_64-linux-gnu")}
    run = boot["command"]
    run([tools["as"], "--64", "--defsym", f"yield_id={number}", "--defsym", f"skip_syscall={int(skip)}",
         HERE / "probe.S", "-o", "yield.o"], cwd=root, env=env)
    run([tools["ld"], "-m", "elf_x86_64", "--build-id=none", "-T", GRUB / "probe.ld", "-o", probe, "yield.o"],
        cwd=root, env=env)
    before, after, resumed = (symbol(probe, name) for name in ("yield_entry", "yield_return", "user_resume"))
    assert after == before + 2
    raw = probe.read_bytes()
    with probe.open("r+b") as file:
        file.truncate(boot["PADDED_BYTES"])
    run([tools["genisoimage"], "-quiet", "-b", "boot/grub/core.img", "-no-emul-boot", "-boot-load-size", "4",
         "-boot-info-table", "-r", "-o", iso, stage], cwd=root, env=env)
    for name, content in (("kernel.elf", kernel.read_bytes()), ("probe.elf", probe.read_bytes())):
        actual = run([tools["isoinfo"], "-R", "-i", iso, "-x", f"/boot/{name}"], cwd=root, env=env)
        assert actual == content and (name != "kernel.elf" or sha(actual) == prior["kernel_sha256"])
    return iso, (before, after, resumed), {"kernel_sha256": prior["kernel_sha256"], "compact_probe_sha256": sha(raw),
                                         "padded_probe_sha256": sha(probe.read_bytes()),
                                         "loader_script_sha256": prior["loader_script_sha256"]}


def register_snapshot(trace):
    """Decode literal general, segment, and translation state from one breakpoint."""
    fields = {"rip": r"^rip: ([0-9a-f_]+)$", "rcx": r"^rcx: ([0-9a-f_]+)$", "rdx": r"^rdx: ([0-9a-f_]+)$",
              "rsp": r"^rsp: ([0-9a-f_]+)$", "rbx": r"^rbx: ([0-9a-f_]+)$",
              "r15": r"^r15: ([0-9a-f_]+)$", "cs": r"^cs:0x([0-9a-f]+),",
              "cs_access": r"^cs:0x[0-9a-f]+, dh=0x([0-9a-f]+),", "cr3": r"^CR3=0x([0-9a-f]+)",
              "cr4": r"^CR4=0x([0-9a-f]+)", "cr0": r"^CR0=0x([0-9a-f]+)", "efer": r"^EFER=0x([0-9a-f]+)"}
    return {name: int(re.search(pattern, trace, re.MULTILINE)[1].replace("_", ""), 16) for name, pattern in fields.items()}


def interpret(text, before, handler, after, resumed, number, skip):
    """Check stage identity, privilege and the restored user context."""
    parts = re.split(r"(?m)^\(0\) Breakpoint ([0-9]+), (0x[0-9a-f]+) in [^\n]+\n", text)
    expected = [(1, before), (3, after), (4, resumed)]
    if not skip:
        expected.insert(1, (2, handler))
    assert len(parts) == 1 + 3 * len(expected), text[-3000:]
    states, raw = {}, {}
    for index, address, trace in zip(parts[1::3], parts[2::3], parts[3::3], strict=True):
        num = int(index)
        assert (num, int(address, 16)) in expected and num not in states
        states[num] = register_snapshot(trace)
        raw[num] = trace.strip().splitlines()
        assert states[num]["rip"] == int(address, 16)
    assert list(states) == [numbering for numbering, _ in expected]
    opcode = r": nop +; 6690$" if skip else r": syscall +; 0f05$"
    assert any(re.search(opcode, line) for line in raw[1]), raw[1]
    initial, returned, user_resume = states[1], states[3], states[4]
    for snap in (initial, returned, user_resume):
        assert snap["cs"] & 3 == 3 and (snap["cs_access"] >> 13) & 3 == 3
        assert snap["r15"] == MARKER and snap["rbx"] == USER_STACK and snap["cr3"] & 0xFFF == 1, snap
        assert snap["cr0"] & (1 << 31) and snap["cr4"] & (1 << 17) and snap["efer"] & (1 << 10)
    assert initial["cr3"] == returned["cr3"] == user_resume["cr3"]
    assert initial["rsp"] == user_resume["rsp"] == USER_STACK
    assert initial["rdx"] == number % (1 << 64)
    if not skip:
        used = states[2]
        assert used["cs"] & 3 == 0 and (used["cs_access"] >> 13) & 3 == 0
        assert used["rcx"] == after and used["rdx"] == initial["rdx"] and used["r15"] == MARKER
        assert used["cr3"] & 0xFFF == 0 and used["cr3"] & ~0xFFF != initial["cr3"] & ~0xFFF
        assert used["rsp"] > (1 << 63) and returned["rcx"] == after
    else:
        assert returned["rsp"] == USER_STACK and returned["rcx"] == initial["rcx"]
    return states, raw


def simulate(bochs, root, args, tools, iso, user_symbols, handler, number, skip):
    """Run the fixed debugger sequence and capture structured transitions."""
    rc = root / "yield.rc"
    policy = "r\ncreg\nsreg\n"
    before, after, resumed = user_symbols
    rc.write_text(f"lbreak {before:#x}\nlbreak {handler:#x}\nlbreak {after:#x}\nlbreak {resumed:#x}\n" +
                  ("c\n" + policy) * (3 if skip else 4) + "q\n")
    cfg = root / "pc99.bochsrc"
    cfg.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    driver = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    proc = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"],
                          cwd=root, env=env, input="", text=True, capture_output=True, timeout=85)
    assert proc.returncode == 0 and not proc.stderr, (proc.returncode, proc.stdout[-4000:], proc.stderr)
    return interpret(proc.stdout, before, handler, after, resumed, number, skip)


def main():
    """Replay real and same-width no-call controls on both exact ELF profiles."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    dirs = {"build": BUILD, "boot": GRUB, "bochs": BOCHS}
    pins = [directory / name for directory in dirs.values() for name in ("check.py", "evidence.json")]
    pins += [GRUB / name for name in ("early.cfg", "probe.S", "probe.ld")]
    input_hashes = {str(path.relative_to(ROOT)): sha(exact(path)) for path in pins}
    helpers = {name: runpy.run_path(str(directory / "check.py")) for name, directory in dirs.items()}
    historic = {name: json.loads((directory / "evidence.json").read_bytes()) for name, directory in dirs.items()}
    compiler, env, versions = helpers["build"]["tools"](args.build_tools)
    assert versions == historic["build"]["tools"]
    media_tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    media_tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools = {"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
             "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
             "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"}
    tool_hashes = {path.name: sha(path.read_bytes()) for path in (*media_tools.values(), *tools.values())}
    assert all(value == historic["bochs"]["tool_artifacts"][name] for name, value in tool_hashes.items())
    results, raw = {}, {}
    with TemporaryDirectory(prefix="llmlang-pc99-yield-") as temporary:
        root = Path(temporary)
        source, file_count = helpers["build"]["checked_source"](args.archive, args.tree, root)
        for profile in ("upstream-default", "fastpath-disabled"):
            built = root / f"build-{profile}"
            result = helpers["build"]["build"](source, profile, root, compiler, env)
            assert result == historic["build"]["profiles"][profile]
            kernel = root / f"{profile}.elf"
            shutil.copyfile(built / "kernel.elf", kernel)
            number, source_abi = abi(source, built)
            shutil.rmtree(built)
            handler = symbol(kernel, "c_handle_syscall")
            results[profile], raw[profile] = {"abi": source_abi}, {}
            for mode in ("yield", "no-syscall"):
                case = root / mode
                case.mkdir()
                skip = mode == "no-syscall"
                iso, user_symbols, proof = media(helpers["boot"], args, media_tools, case, kernel, number, skip)
                states, trace = simulate(helpers["bochs"], case, args, tools, iso, user_symbols, handler, number, skip)
                results[profile][mode] = {"media": proof, "handler_address": handler, "breakpoints": states}
                raw[profile][mode] = trace
                shutil.rmtree(case)
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "input_hashes": input_hashes,
                      "tool_hashes": tool_hashes, "probe_source_sha256": sha((HERE / "probe.S").read_bytes()),
                      "checked_source_files": file_count, "results": results,
                      "proof_sessions_replayed": 0}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
