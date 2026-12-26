"""Observe the pinned PC99 boot's XSAVE admission and XCR0 transition."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
from shlex import join
import struct
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
FOLDERS = {"build": RT / "SEL4-X64-BUILD-SCOPE-01", "grub": RT / "SEL4-X64-BOOT-QUALIFICATION-01",
           "bochs": RT / "SEL4-X64-BOCHS-BOOT-01", "invpcid": RT / "SEL4-X64-PC99-INVPCID-01"}
SOURCE_FILES = ("src/arch/x86/machine/fpu.c", "src/arch/x86/config.cmake",
                "include/arch/x86/arch/machine/cpu_registers.h", "include/arch/x86/arch/machine/fpu.h")
PROFILES = ("upstream-default", "fastpath-disabled")
REGISTER = re.compile(r"(?m)^(rax|rbx|rcx|rdx|r15|rip):\s+([0-9a-f_]+)\b")
CONTROL = re.compile(r"(?m)^(CR0|CR3|CR4|XCR0|EFER)=0x([0-9a-f]+)\b")


def sha(body):
    """Identify exact fixture, artifact and emulator tool bytes."""
    return sha256(body).hexdigest()


def exact(path, pin):
    """Bind a predecessor input to its immutable repository bytes."""
    data = subprocess.check_output(["git", "show", f"{pin}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes(), path
    return data


def prerequisites(protocol):
    """Read the historic build, media, emulator and ISA observation identities."""
    files = [directory / "evidence.json" for directory in FOLDERS.values()]
    files += [FOLDERS[key] / "check.py" for key in ("grub", "bochs")]
    files += [FOLDERS["grub"] / name for name in ("early.cfg", "probe.S", "probe.ld")]
    files += [FOLDERS["bochs"] / "raw-observation.json", FOLDERS["invpcid"] / "raw-observation.json"]
    digests = {str(path.relative_to(ROOT)): sha(exact(path, protocol["baseline"])) for path in files}
    return {key: json.loads((directory / "evidence.json").read_bytes()) for key, directory in FOLDERS.items()}, digests


def source_scope(archive, tree_path, upstream):
    """Check Git identities and extract ordered source admission markers."""
    tree = json.loads(tree_path.read_text())
    assert tree["sha"] == upstream and not tree["truncated"]
    pins = {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in SOURCE_FILES}
    code, records = {}, {}
    with tarfile.open(archive, "r|gz") as tar:
        for member in tar:
            _, _, name = member.name.partition("/")
            if name not in pins:
                continue
            data = tar.extractfile(member).read()
            git = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
            assert git == pins[name]
            code[name] = data.decode()
            records[name] = {"git_blob": git, "sha256": sha(data)}
    assert code.keys() == pins.keys()
    fpu = code[SOURCE_FILES[0]]
    markers = ("x86_cpuid_ecx(1, 0) & BIT(26)", "write_cr4(read_cr4() | CR4_OSXSAVE)",
               "write_xcr0(desired_features)", "x86_cpuid_ebx(0x0d, 0x0) > CONFIG_XSAVE_SIZE",
               'asm volatile("ldmxcsr %0"')
    indexes = [fpu.index(marker) for marker in markers]
    assert indexes == sorted(indexes)
    assert re.search(r"#define CR4_OSXSAVE\s+BIT\(18\)", code[SOURCE_FILES[2]])
    assert re.search(r"#define MXCSR_INIT_VALUE\s+0x1f80", code[SOURCE_FILES[3]])
    return {"files": records, "source_admission_lines": dict(zip(markers, (fpu.count("\n", 0, at) + 1 for at in indexes),
                                                             strict=True))}


def configuration(build):
    """Reconstruct both exact generated configurations from the preserved raw default."""
    raw = (HERE / "default-configuration.json").read_bytes()
    assert raw.count(b'"FASTPATH": true,') == 1
    variants = {PROFILES[0]: raw, PROFILES[1]: raw.replace(b'"FASTPATH": true,', b'"FASTPATH": false,')}
    config = {}
    keys = ("XSAVE", "XSAVE_XSAVE", "XSAVE_FEATURE_SET", "XSAVE_SIZE", "KERNEL_X86_FPU", "FASTPATH")
    for profile, body in variants.items():
        assert sha(body) == build["profiles"][profile]["generated_configuration_sha256"]
        values = json.loads(body)
        assert values["KERNEL_X86_FPU"] == "XSAVE" and values["XSAVE"] and values["XSAVE_XSAVE"]
        config[profile] = {"configuration_sha256": sha(body), "selected": {key: values[key] for key in keys}}
    return config


def instruction_view(kernel, expected_elf, selected):
    """Select exact symbol instructions and independently match their PT_LOAD bytes."""
    raw = kernel.read_bytes()
    assert sha(raw) == expected_elf
    ident, kind, machine, _, _, phoff, _, _, _, phsize, count, *_ = struct.unpack_from("<16sHHIQQQIHHHHHH", raw)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and (kind, machine, phsize) == (2, 62, 56)
    loads = [struct.unpack_from("<IIQQQQQQ", raw, phoff + phsize * slot) for slot in range(count)]
    disasm = subprocess.check_output(["/usr/bin/objdump", "-w", "-d", "--disassemble=Arch_initFpu", kernel], text=True)
    rows = [(int(pc, 16), bytes.fromhex(opcode), asm.strip()) for pc, opcode, asm in
            re.findall(r"(?m)^([0-9a-f]+):\t([0-9a-f][0-9a-f](?: [0-9a-f][0-9a-f])*)\s*\t(.+)$", disasm)]
    offsets = {}
    for pc, opcode, _ in rows:
        (off,) = (offset + pc - start for tag, flags, offset, start, _, size, _, _ in loads
                  if tag == 1 and flags & 1 and start <= pc and pc + len(opcode) <= start + size)
        assert raw[off:off + len(opcode)] == opcode, hex(pc)
        offsets[pc] = off
    cpuid = next(index for index, (_, opcode, _) in enumerate(rows) if opcode == bytes.fromhex("0fa2"))
    xset = next(index for index, (_, opcode, _) in enumerate(rows) if opcode == bytes.fromhex("0f01d1"))
    assert rows[cpuid + 1][1] == bytes.fromhex("81e100000004")
    jump = rows[cpuid + 2]
    assert jump[1][0] == 0x74
    refusal_pc = jump[0] + 2 + int.from_bytes(jump[1][1:], signed=True, byteorder="little")
    refusal = next(row for row in rows if row[0] == refusal_pc)
    assert refusal[1] == bytes.fromhex("31c0")
    assert rows[xset - 3][1] == bytes.fromhex("31d2") and rows[xset - 1][1] == bytes.fromhex("89d1")
    mask = int(selected["XSAVE_FEATURE_SET"])
    assert rows[xset - 2][1] == bytes.fromhex("b8") + mask.to_bytes(4, "little")
    size = int(selected["XSAVE_SIZE"])
    assert rows[xset + 3][1] == b"\x81\xfb" + size.to_bytes(4, "little")
    named = {"cpuid": rows[cpuid], "cpuid_successor": rows[cpuid + 1], "xsetbv": rows[xset],
             "xsetbv_successor": rows[xset + 1], "size_compare": rows[xset + 3], "refusal": refusal}
    return {name: {"pc": pc, "bytes": opcode.hex(), "disassembly": asm, "file_offset": offsets[pc]}
            for name, (pc, opcode, asm) in named.items()}


def sparse_media(grub, tools, args, root, kernel):
    """Keep the media builder's extracted-byte checks while writing an identical sparse ISO."""
    namespace = grub["make_iso"].__globals__
    native = namespace["command"]

    def streamed(command, *, cwd, env):
        """Stream the normal ISO byte sequence and avoid allocating all-zero chunks on disk."""
        if command[0] != tools["genisoimage"]:
            return native(command, cwd=cwd, env=env)
        where = command.index("-o")
        output = command[where + 1]
        data = native(command[:where] + command[where + 2:], cwd=cwd, env=env)
        assert 12 * 1024**2 < len(data) < 16 * 1024**2
        with output.open("wb") as stream:
            for at in range(0, len(data), 8192):
                part = data[at:at + 8192]
                if part.count(0) == len(part):
                    stream.seek(len(part), 1)
                else:
                    stream.write(part)
            stream.truncate(len(data))
        assert output.read_bytes() == data and output.stat().st_blocks * 512 < 2 * 1024**2
        return b""

    namespace["command"] = streamed
    try:
        return grub["make_iso"](args.grub_tools, tools, root, kernel, True)
    finally:
        namespace["command"] = native


def debug(bochs, tools, args, root, iso, sites, mode):
    """Run bounded read-only Bochs stepping over the selected instructions."""
    tag = root / mode
    tag.mkdir()
    config = bochs["configuration"](tools["bios"], tools["vga"], iso, tag)
    excluded = {"inconsistent-xsave": "xsave",
                "absent-xsave": "xsave,xsaveopt,avx,avx2,avx_f16c,avx_fma"}.get(mode)
    if excluded:
        config = config.replace("reset_on_triple_fault=0\n",
                                f'reset_on_triple_fault=0, exclude_features="{excluded}"\n')
    cfg = tag / "pc99.bochsrc"
    cfg.write_text(config)
    rc = tag / "observe.rc"
    pcs = [sites["cpuid"]["pc"], sites["xsetbv"]["pc"]]
    pcs += [sites["refusal"]["pc"]] if mode == "absent-xsave" else [sites["size_compare"]["pc"], 0x40000A]
    snapshot = "r\ncreg\nsreg\n"
    run_steps = "c\n" + snapshot + "step 1\n" + snapshot
    run_steps += ("c\n" + snapshot + "step 1\n" + snapshot + "c\n" + snapshot + "c\n" + snapshot
                  if mode == "normal" else "c\n" + snapshot)
    rc.write_text("".join(f"lbreak {pc:#x}\n" for pc in pcs) + run_steps + "q\n")
    driver = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    proc = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"],
                          cwd=tag, env=env, input="", text=True, capture_output=True, timeout=55)
    if mode == "inconsistent-xsave":
        (panic,) = re.findall(r"(?m)^\[CPU0 +\] PANIC: (.*)$", proc.stdout)
        assert proc.returncode == 1 and not proc.stderr and panic == "AVX is enabled when XSAVE is not supported !"
        return {"exit": proc.returncode, "diagnostic": panic, "excluded": excluded}
    assert proc.returncode == 0 and not proc.stderr, (proc.returncode, proc.stderr, proc.stdout[-2500:])
    return proc.stdout


def snapshots(output, sites, mode):
    """Parse breakpoint IDs and keep before and retirement states separate."""
    parts = re.split(r"(?m)^\(0\) Breakpoint (\d), (0x[0-9a-f]+) in [^\n]+\n", output)
    expected = (("1", "cpuid"), ("2", "xsetbv"), ("3", "size_compare"), ("4", "user")) if mode == "normal" else (
        ("1", "cpuid"), ("3", "refusal"))
    assert list(parts[1::3]) == [key for key, _ in expected], output[-3600:]
    states, raw = {}, {}
    for (number, name), address, tail in zip(expected, parts[2::3], parts[3::3], strict=True):
        assert int(address, 16) == (0x40000A if name == "user" else sites[name]["pc"])
        pieces = tail.split("Next at t=")[1:]
        assert len(pieces) == (2 if name in ("cpuid", "xsetbv") else 1), (number, tail)
        for index, trace in enumerate(pieces):
            key = f"{name}_{'after' if index else 'before'}"
            state = {reg: int(value.replace("_", ""), 16) for reg, value in REGISTER.findall(trace)}
            state.update({reg.lower(): int(value, 16) for reg, value in CONTROL.findall(trace)})
            (selector,) = re.findall(r"(?m)^cs:0x([0-9a-f]+),", trace)
            state["cs"] = int(selector, 16)
            states[key] = state
            raw[key] = trace.splitlines()
            observed = 0x40000A if name == "user" else sites[name + ("_successor" if index else "")]["pc"]
            assert state["rip"] == observed
            if name != "user" and not index:
                opcode = sites[name]["bytes"]
                assert any(row.strip().endswith(f"; {opcode}") for row in raw[key]), (name, opcode, raw[key][:3])
    return states, raw


def match(trace, linked, config, prior_user, mode):
    """Check the observed feature bit, mask write and association with the prior inert probe."""
    cpuid, after_cpuid = trace["cpuid_before"], trace["cpuid_after"]
    assert cpuid["rax"] == 1 and cpuid["rcx"] == 0 and cpuid["cs"] & 3 == 0
    assert cpuid["cr4"] & (1 << 9) and not cpuid["cr4"] & (1 << 18)
    assert not cpuid["cr0"] & ((1 << 2) | (1 << 3))
    assert bool(after_cpuid["rcx"] & (1 << 26)) == (mode == "normal")
    if mode == "absent-xsave":
        refusal = trace["refusal_before"]
        assert refusal["rip"] == linked["refusal"]["pc"] and not refusal["cr4"] & (1 << 18)
        return
    before, after = trace["xsetbv_before"], trace["xsetbv_after"]
    mask = int(config["XSAVE_FEATURE_SET"])
    assert (before["rax"], before["rdx"], before["rcx"]) == (mask, 0, 0)
    assert before["cr4"] & (1 << 18) and before["xcr0"] != mask
    assert before["rip"] == linked["xsetbv"]["pc"] and before["cs"] & 3 == 0
    assert (after["rip"], after["xcr0"]) == (linked["xsetbv_successor"]["pc"], mask)
    assert after["cr4"] == before["cr4"]
    assert trace["size_compare_before"]["rbx"] <= int(config["XSAVE_SIZE"])
    user = trace["user_before"]
    assert user["xcr0"] == mask
    assert all(user[key] == prior_user[key] for key in ("rip", "r15", "cr0", "cr3", "cr4", "efer", "cs"))


def refusal_controls(trace, linked, config, user):
    """Refuse locally changed observations without modifying guest memory or code."""
    controls = (("missing-xsave-bit", "cpuid_after", "rcx", 1 << 26),
                ("wrong-xcr0-mask", "xsetbv_after", "xcr0", 1),
                ("wrong-retirement-address", "xsetbv_after", "rip", 1))
    result = {}
    for name, checkpoint, field, mask in controls:
        alternative = trace | {checkpoint: trace[checkpoint] | {field: trace[checkpoint][field] ^ mask}}
        try:
            match(alternative, linked, config, user, "normal")
        except AssertionError:
            result[name] = "refused"
        else:
            raise AssertionError(name)
    return result


def main():
    """Run the pinned image and mask checks with bounded Bochs observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    protocol_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(protocol_raw)
    previous, digests = prerequisites(protocol)
    static = source_scope(args.archive, args.tree, protocol["upstream"])
    views = configuration(previous["build"])
    grub, bochs = (runpy.run_path(str(FOLDERS[key] / "check.py")) for key in ("grub", "bochs"))
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "objdump")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin",
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin",
                  "pty": Path("/usr/bin/script")})
    tool_hash = {path.name: sha(path.read_bytes()) for path in tools.values()}
    expected = previous["bochs"]["tool_artifacts"]
    assert all(expected[name] == value for name, value in tool_hash.items() if name != "objdump")
    for path in (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0"):
        assert expected[path.name] == sha(path.read_bytes())
    prior_inert = json.loads((FOLDERS["bochs"] / "raw-observation.json").read_text())["seed_37"]
    prior_invalidation = json.loads((FOLDERS["invpcid"] / "raw-observation.json").read_text())["seed_37"]
    raw, profiles = {}, {}
    for profile in PROFILES:
        kernel = args.images / f"{profile}.elf"
        built = previous["build"]["profiles"][profile]
        selected = views[profile]["selected"]
        linked = instruction_view(kernel, built["elf_sha256"], selected)
        with TemporaryDirectory(prefix="xsave-study-", dir=args.scratch) as temporary:
            root = Path(temporary)
            iso, media = sparse_media(grub, tools, args, root, kernel)
            old = previous["bochs"]["results"][profile]
            assert media == old["media"]
            normal, normal_output = snapshots(debug(bochs, tools, args, root, iso, linked, "normal"), linked, "normal")
            match(normal, linked, selected, old["registers"], "normal")
            archived = {}
            for label, lines in (("earlier-invpcid", prior_invalidation[profile]["before"]),
                                 ("earlier-inert-user", prior_inert[profile]["debugger_breakpoint_and_registers"])):
                archived[label] = {key.lower(): int(value, 16) for key, value in CONTROL.findall("\n".join(lines))}
            assert normal["xsetbv_before"]["xcr0"] == archived["earlier-invpcid"]["xcr0"] == 1
            assert normal["user_before"]["xcr0"] == archived["earlier-inert-user"]["xcr0"] == 3
            result = {"configuration": views[profile], "media": media, "linked": linked, "normal": normal,
                      "prior_phase_states": archived,
                      "altered_receipt_controls": refusal_controls(normal, linked, selected, old["registers"])}
            raw[profile] = {"normal": normal_output}
            if profile == "fastpath-disabled":
                result["xs_only_model_refusal"] = debug(bochs, tools, args, root, iso, linked, "inconsistent-xsave")
                negative, negative_output = snapshots(debug(bochs, tools, args, root, iso, linked, "absent-xsave"),
                                                      linked, "absent-xsave")
                match(negative, linked, selected, old["registers"], "absent-xsave")
                result["absent_xsave"] = {"state": negative,
                                          "excluded": ["xsave", "xsaveopt", "avx", "avx2", "avx_f16c", "avx_fma"]}
                raw[profile]["absent_xsave"] = negative_output
            profiles[profile] = result
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"study": protocol["id"], "protocol_sha256": sha(protocol_raw), "baseline": protocol["baseline"],
                      "upstream": protocol["upstream"], "pinned_inputs": digests, "tools_sha256": tool_hash,
                      "python": platform.python_version(), "source": static, "profiles": profiles},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
