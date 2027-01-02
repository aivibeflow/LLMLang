"""Observe exact stock PC99 SYSCALL and SYSRETQ flags, selectors, and startup MSR inputs."""

import argparse
from copy import deepcopy
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
from shlex import join
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
YIELD = RT / "SEL4-X64-BOCHS-YIELD-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
INIT_MSRS = ("LSTAR", "FMASK", "STAR")
GPRS = ("rax", "rcx", "rdx", "rsp", "r11", "r15", "rip")


def digest(data):
    """Identify an exact tool, source or executable bytestring."""
    return sha256(data).hexdigest()


def source_scope(source):
    """Recompute the PC99 boot syscall operands from their pinned macros and code."""
    files = {}
    for relative, expected in PROTOCOL["source_git_blobs"].items():
        raw = (source / relative).read_bytes()
        assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == expected
        files[relative] = raw.decode()
    layout = files["include/arch/x86/arch/64/mode/object/structures.h"]
    rules = files["include/arch/x86/arch/object/structures.h"]
    assert "#define SEL_CS_0    (GDT_CS_0 << 3)" in rules
    assert "#define SEL_CS_3    ((GDT_CS_3 << 3) | 3)" in rules
    raw = files["include/arch/x86/arch/machine/cpu_registers.h"].replace("\\\n", "")
    mask_line = re.search(r"(?m)^#define FLAGS_SYSCALL_MASK\s+(.+)$", raw)[1]
    mask = 0
    for name in re.findall(r"\bFLAGS_\w+\b", mask_line):
        expression = re.search(rf"(?m)^#define {name}\s+(.+)$", raw)[1]
        bits = re.findall(r"BIT\((\d+)\)", expression)
        assert bits
        for bit in bits:
            mask |= 1 << int(bit)
    kernel, user = [int(re.search(rf"(?m)^#define GDT_CS_{ring}\s+(\d+)$", layout)[1]) for ring in (0, 3)]
    header = files["include/arch/x86/arch/machine.h"]
    addresses = {name: int(re.search(rf"(?m)^#define IA32_{name}_MSR\s+(0x[0-9A-Fa-f]+)", header)[1], 16)
                 for name in INIT_MSRS}
    assert "init_syscall_msrs();" in files["src/arch/x86/kernel/boot.c"]
    for pattern in ("&handle_fastsyscall", "IA32_FMASK_MSR, FLAGS_SYSCALL_MASK", "SEL_CS_0 << 32",
                    "SEL_CS_3 << 48"):
        assert pattern in files["src/arch/x86/64/kernel/vspace.c"]
    assert '"sysretq\\n"' in files["src/arch/x86/64/c_traps.c"]
    return {"msr_addresses": addresses, "fmask": mask, "star": ((kernel << 3) << 32) | (((user << 3) | 3) << 48)}


def linked_scope(kernel, tools, helpers, sources):
    """Find the actual inlined startup writes and the linked non-MCS SYSRETQ."""
    elf = kernel.read_bytes()
    writes = {}
    code = subprocess.check_output([tools["objdump"], "--disassemble=init_cpu", kernel], text=True)
    assert "<init_cpu>:" in code
    for name, number in sources["msr_addresses"].items():
        span = code.split(f"$0x{number:x},%ecx", 1)[1]
        hit = re.search(r"(?m)^([0-9a-f]+):\s+0f 30\s+wrmsr$", span)
        assert hit
        address = int(hit[1], 16)
        assert helpers["loaded_bytes"](elf, address, 2) == b"\x0f\x30"
        writes[name] = address
    assert list(writes.values()) == sorted(set(writes.values()))
    return_code = subprocess.check_output([tools["objdump"], "--disassemble=restore_user_context", kernel], text=True)
    (address,) = re.findall(r"(?m)^([0-9a-f]+):\s+48 0f 07\s+sysretq$", return_code)
    ret = int(address, 16)
    assert helpers["loaded_bytes"](elf, ret, 3) == b"\x48\x0f\x07"
    return {"writes": writes, "lstar": helpers["symbol"](kernel, "handle_fastsyscall"), "sysret": ret}


def sparse_yield(probe, grub, args, tools, root, kernel, control):
    """Reuse the exact archived probe and media builder with sparse storage."""
    native = grub["command"]

    def write_sparse(command, *, cwd, env):
        """Preserve ordinary genisoimage bytes while avoiding allocated zero ranges."""
        if command[0] != tools["genisoimage"]:
            return native(command, cwd=cwd, env=env)
        index = command.index("-o")
        output = command[index + 1]
        image = native(command[:index] + command[index + 2:], cwd=cwd, env=env)
        with output.open("wb") as stream:
            for at in range(0, len(image), 8192):
                chunk = image[at:at + 8192]
                if any(chunk):
                    stream.write(chunk)
                else:
                    stream.seek(len(chunk), 1)
            stream.truncate(len(image))
        assert output.read_bytes() == image and output.stat().st_blocks * 512 < 2 * 1024**2
        return b""

    with patch.dict(grub, {"command": write_sparse}), patch.dict(grub["make_iso"].__globals__, {"command": write_sparse}):
        return probe["media"](grub, args, tools, root, kernel, -7, control)


def read_state(raw):
    """Decode the selected registers, cached segment attributes and instruction from raw text."""
    patterns = {name: rf"^{name} *: ([0-9a-f_]+)$" for name in GPRS}
    patterns |= {"rflags": r"^eflags: 0x([0-9a-f]+):", "cr3": r"^CR3=0x([0-9a-f]+)\b",
                 "efer": r"^EFER=0x([0-9a-f]+)\b", "cs": r"^cs:0x([0-9a-f]+),", "ss": r"^ss:0x([0-9a-f]+),",
                 "code_dh": r"^cs:0x[0-9a-f]+, dh=0x([0-9a-f]+),", "stack_dh": r"^ss:0x[0-9a-f]+, dh=0x([0-9a-f]+),"}
    state = {}
    for name, pattern in patterns.items():
        (value,) = re.findall(pattern, raw, re.M)
        state[name] = int(value.replace("_", ""), 16)
    (encoding,) = re.findall(r"(?m)^\(0\) \[0x[0-9a-f]+\].*; ([0-9a-f]+)$", raw)
    state["bytes"] = encoding
    return state


def observe(bochs, args, tools, root, iso, linked, probes, control):
    """Observe one-instruction steps at the stock writes, entry and return."""
    before, _, restored = probes
    sites = [*linked["writes"].values(), before, linked["sysret"], restored]
    commands = ["r", "creg", "sreg"]
    records = [(label + suffix, command) for label in INIT_MSRS
               for suffix, command in (("_before", "c"), ("_after", "step 1"))]
    records += [("user_before", "c"), ("entry_or_noop", "step 1")]
    if not control:
        records += [("sysret", "c"), ("user_after", "step 1")]
    records += [("user_restored", "c")]

    rc, cfg = root / "study.rc", root / "pc99.bochsrc"
    script = [*(f"lbreak {address:#x}" for address in sites)]
    for _, action in records:
        script.extend([action, *commands])
    rc.write_text("\n".join([*script, "q", ""]))
    cfg.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    command = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    ran = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(command), "/dev/null"],
                         cwd=root, env=env, input="", text=True, capture_output=True, timeout=90)
    assert ran.returncode == 0 and not ran.stderr, (ran.returncode, ran.stderr, ran.stdout[-4500:])
    trace = ran.stdout[ran.stdout.index("(0) Breakpoint 1,"):]
    actual = [int(number) for number in re.findall(r"(?m)^\(0\) Breakpoint (\d+),", trace)]
    expected = [1, 2, 3, 4, 6] if control else [1, 2, 3, 4, 5, 6]
    assert actual == expected, actual
    pieces = re.split(r"(?m)^Next at t=(\d+)\n", trace)
    blocks, samples, previous = {}, {}, None
    for (label, action), tick, text in zip(records, pieces[1::2], pieces[2::2], strict=True):
        count = int(tick)
        if action == "step 1":
            assert count == previous + 1, (label, previous, count)
        previous = count
        blocks[label] = [line for line in text.splitlines() if re.match(
            r"^\(0\) \[|^(?:rax|rcx|rdx|rsp|r11|r15|rip|eflags|CR3|EFER|cs|ss) *:", line)
                         or line.startswith(("CR3=", "EFER="))]
        samples[label] = read_state("\n".join(blocks[label]))
    return samples, {"register_lines": blocks, "breakpoint_order": actual}


def validate(samples, linked, probes, sources, control):
    """Compute the narrow architectural projection independently of the emulator output."""
    values = {"LSTAR": linked["lstar"], "FMASK": sources["fmask"], "STAR": sources["star"]}
    for name, value in values.items():
        before, after = [samples[name + suffix] for suffix in ("_before", "_after")]
        assert before["rip"] == linked["writes"][name] and before["bytes"] == "0f30"
        assert before["cs"] & 3 == 0 and after["cs"] == before["cs"]
        assert after["rip"] == before["rip"] + 2
        assert before["rcx"] & 0xffffffff == sources["msr_addresses"][name]
        actual = ((before["rdx"] & 0xffffffff) << 32) | (before["rax"] & 0xffffffff)
        assert actual == value, (name, actual, value)
    user = samples["user_before"]
    enter = samples["entry_or_noop"]
    resume = samples["user_restored"]
    assert user["rip"] == probes[0] and user["efer"] & 1 and user["rflags"] & 0x200
    assert user["cs"] & 3 == 3 and resume["cs"] & 3 == 3
    assert resume["rip"] == probes[2] and resume["rsp"] == user["rsp"] == 0x400ff0
    assert resume["r15"] == user["r15"] == 0x4c4c4d4c50433939
    if control:
        assert user["bytes"] == "6690" and enter["rip"] == probes[1]
        assert all(enter[field] == user[field] for field in ("cs", "ss", "rflags", "rcx", "r11", "cr3"))
        return values
    kernel_selector = values["STAR"] >> 32 & 0xfffc
    user_selector = values["STAR"] >> 48 & 0xffff
    assert user["bytes"] == "0f05" and enter["rip"] == values["LSTAR"]
    assert (enter["cs"], enter["ss"]) == (kernel_selector, kernel_selector + 8)
    assert enter["code_dh"] >> 13 & 3 == enter["stack_dh"] >> 13 & 3 == 0
    assert enter["r11"] == user["rflags"] and enter["rcx"] == probes[1]
    assert enter["rflags"] == user["rflags"] & ~values["FMASK"]
    before, returned = samples["sysret"], samples["user_after"]
    assert before["rip"] == linked["sysret"] and before["bytes"] == "480f07" and before["cs"] & 3 == 0
    assert before["r11"] == user["rflags"] == returned["rflags"] and before["rcx"] == returned["rip"] == probes[1]
    assert (returned["cs"], returned["ss"]) == ((user_selector + 16) | 3, (user_selector + 8) | 3)
    assert returned["code_dh"] >> 13 & 3 == returned["stack_dh"] >> 13 & 3 == 3
    assert resumed_projection(returned, resume) and user["cr3"] == returned["cr3"]
    return values


def resumed_projection(returned, resume):
    """Check that the user stack stub keeps the sampled flag and segment projection."""
    return all(returned[field] == resume[field] for field in ("cs", "ss", "rflags", "cr3", "r15"))


def reject_changed_record(samples, linked, probes, sources):
    """Refuse changed architectural premises using offline copies only."""
    controls = {"entry_masked_if": ("entry_or_noop", "rflags", 1 << 9),
                "entry_saved_r11": ("entry_or_noop", "r11", 1 << 9),
                "return_cs": ("user_after", "cs", 0x10),
                "lstar_operand": ("LSTAR_before", "rax", 1)}
    for name, (scope, field, bit) in controls.items():
        changed = deepcopy(samples)
        changed[scope][field] ^= bit
        try:
            validate(changed, linked, probes, sources, False)
        except AssertionError:
            continue
        raise AssertionError(name)
    return sorted(controls)


def main():
    """Compare both exact profiles and the ordinary same-width no-op controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    for name, expected in PROTOCOL["inputs"].items():
        assert digest((RT / name).read_bytes()) == expected, name
    sources = source_scope(args.source)
    boot = runpy.run_path(str(BOCHS / "check.py"))
    grub = runpy.run_path(str(GRUB / "check.py"))
    probe = runpy.run_path(str(YIELD / "check.py"))
    helpers = runpy.run_path(str(RT / "SEL4-X64-YIELD-DISPATCH-01/check.py")) | {"symbol": probe["symbol"]}
    historical = json.loads((YIELD / "evidence.json").read_text())
    old_bochs = json.loads((BOCHS / "evidence.json").read_text())
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    paths = [*tools.values(), *(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")]
    tool_pins = {path.name: digest(path.read_bytes()) for path in paths}
    assert all(old_bochs["tool_artifacts"][key] == value for key, value in tool_pins.items()
               if key not in ("nm", "objdump"))
    results, raw = {}, {}
    for profile in PROTOCOL["cases"]["profiles"]:
        image = args.images / (profile + ".elf")
        assert digest(image.read_bytes()) == historical["results"][profile]["yield"]["media"]["kernel_sha256"]
        linked = linked_scope(image, tools, helpers, sources)
        results[profile], raw[profile] = {"linked": linked}, {}
        for label, control in (("yield", False), ("no-syscall", True)):
            with TemporaryDirectory(prefix="pc99-syscall-flags-", dir=args.scratch) as directory:
                root = Path(directory)
                iso, probes, media = sparse_yield(probe, grub, args, tools, root, image, control)
                assert media == historical["results"][profile][label]["media"], (profile, label)
                samples, trace = observe(boot, args, tools, root, iso, linked, probes, control)
                values = validate(samples, linked, probes, sources, control)
                refusals = [] if control else reject_changed_record(samples, linked, probes, sources)
            results[profile][label] = {"media": media, "states": samples, "msr_operands": values,
                                       "refused_offline_records": refusals}
            raw[profile][label] = trace
    args.raw.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "python": platform.python_version(),
                      "protocol_sha256": digest((HERE / "protocol.json").read_bytes()), "source_model": sources,
                      "tools_sha256": tool_pins, "checker_sha256": digest(Path(__file__).read_bytes()),
                      "profiles": results}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
