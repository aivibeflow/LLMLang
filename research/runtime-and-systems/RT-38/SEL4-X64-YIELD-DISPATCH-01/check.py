"""Observe the linked Yield dispatcher and scheduler calls on both exact PC99 ELFs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "8237042e191835f1fbc44dde1a7a15eb025319f5"
YIELD = HERE.parent / "SEL4-X64-BOCHS-YIELD-01"
GRUB = HERE.parent / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = HERE.parent / "SEL4-X64-BOCHS-BOOT-01"


def digest(data):
    """Identify the exact bytes of a dependency, ELF or tool."""
    return sha256(data).hexdigest()


def exact(path):
    """Check replay dependencies against their published Git blobs."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def loaded_bytes(elf, address, size):
    """Read bytes in a single file-backed ELF64 load segment."""
    assert elf[:7] == b"\x7fELF\x02\x01\x01"
    ph_offset = struct.unpack_from("<Q", elf, 32)[0]
    ph_size, ph_count = struct.unpack_from("<HH", elf, 54)
    assert ph_size == 56
    segments = [struct.unpack_from("<II6Q", elf, ph_offset + i * ph_size) for i in range(ph_count)]
    offset, = [base + address - start for kind, _, base, start, _, length, _, _ in segments
               if kind == 1 and start <= address <= start + length - size]
    return elf[offset:offset + size]


def linked_dispatch(path, elf, number):
    """Decode the index and linked table entry, then find the selected call sites."""
    code = subprocess.check_output(["/usr/bin/objdump", "--disassemble=handleSyscall", path], text=True)
    header = re.search(r"(?m)^([0-9a-f]+) <handleSyscall>:", code)
    index = re.search(r"(?m)^([0-9a-f]+):\s+(48 8d 47 08)\s+lea\s+0x8\(%rdi\),%rax$", code)
    jump = re.search(r"(?m)^([0-9a-f]+):\s+(ff 24 c5 (?:[0-9a-f]{2} ){3}[0-9a-f]{2})\s+jmp", code)
    entry, jump_pc = int(header[1], 16), int(jump[1], 16)
    opcode = bytes.fromhex(jump[2])
    assert int(index[1], 16) + 4 == jump_pc
    assert loaded_bytes(elf, jump_pc, len(opcode)) == opcode
    slot_index = number + bytes.fromhex(index[2])[-1]
    table_base = int.from_bytes(opcode[3:], "little", signed=True) % (1 << 64)
    slot_address = table_base + 8 * slot_index
    slot_bytes = loaded_bytes(elf, slot_address, 8)
    branch = int.from_bytes(slot_bytes, "little")
    assert re.search(rf"(?m)^{branch:x}:.*<ksCurThread>$", code)

    calls = {}
    for target in ("tcbSchedDequeue", "tcbSchedAppend", "schedule", "activateThread"):
        (pc, raw, destination), = re.findall(
            rf"(?m)^([0-9a-f]+):\s+(e8 (?:[0-9a-f]{{2}} ){{3}}[0-9a-f]{{2}})\s+call\s+"
            rf"([0-9a-f]+) <{target}>$", code)
        address, destination, raw = int(pc, 16), int(destination, 16), bytes.fromhex(raw)
        assert loaded_bytes(elf, address, len(raw)) == raw
        assert address + 5 + int.from_bytes(raw[1:], "little", signed=True) == destination
        calls[target] = {"site": address, "target": destination, "bytes": raw.hex()}
    assert branch < calls["tcbSchedDequeue"]["site"] < calls["tcbSchedAppend"]["site"]
    return {"entry": entry, "jump_pc": jump_pc, "jump_bytes": opcode.hex(), "table_base": table_base,
            "slot_index": slot_index, "slot_address": slot_address, "slot_bytes": slot_bytes.hex(),
            "branch": branch, "calls": calls}


def debugger(output, checkpoints, expected, read_registers):
    """Check the exact runtime checkpoint order and preserve the observed states."""
    parts = re.split(r"(?m)^\(0\) Breakpoint (\d+), (0x[0-9a-f]+) in [^\n]+\n", output)
    visits = list(zip(parts[1::3], parts[2::3], parts[3::3], strict=True))
    assert [int(number) for number, _, _ in visits] == expected, output[-3500:]
    states, raw = {}, {}
    for number, address, body in visits:
        label, pc = checkpoints[int(number) - 1]
        state = read_registers(body)
        for reg in ("rax", "rdi"):
            state[reg] = int(re.search(rf"(?m)^{reg}: ([0-9a-f_]+)$", body)[1].replace("_", ""), 16)
        assert pc == int(address, 16) == state["rip"]
        assert state["cs"] & 3 == (3 if label.startswith("user_") else 0)
        states[label], raw[label] = state, body.strip().splitlines()
    return states, raw


def emulate(args, root, iso, tools, config, checkpoints, expected, reader):
    """Observe one selected probe using read-only Bochs breakpoints."""
    rc, cfg = root / "dispatch.rc", root / "pc99.bochsrc"
    rc.write_text("".join(f"lbreak {pc:#x}\n" for _, pc in checkpoints)
                  + "c\nr\ncreg\nsreg\n" * len(expected) + "q\n")
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    cmd = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    result = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(cmd), "/dev/null"], cwd=root, env=env,
                            input="", text=True, capture_output=True, timeout=85)
    assert result.returncode == 0 and not result.stderr, (result.returncode, result.stdout[-4000:], result.stderr)
    return debugger(result.stdout, checkpoints, expected, reader)


def main():
    """Bind current machine observations to the earlier ABI, media and tool receipts."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("images", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    dependencies = [YIELD / name for name in ("check.py", "probe.S", "evidence.json")]
    dependencies += [GRUB / name for name in ("check.py", "probe.ld", "probe.S", "early.cfg")]
    dependencies += [BOCHS / "check.py"]
    pins = {str(path.relative_to(ROOT)): digest(exact(path)) for path in dependencies}
    prior = json.loads(exact(YIELD / "evidence.json"))
    probe, grub, bochs = (runpy.run_path(str(directory / "check.py")) for directory in (YIELD, GRUB, BOCHS))
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    hashes = {path.name: digest(path.read_bytes()) for path in tools.values()}
    assert hashes == prior["tool_hashes"]
    hashes["objdump"] = digest(Path("/usr/bin/objdump").read_bytes())
    evidence, traces = {}, {}
    for profile, old in prior["results"].items():
        kernel = args.images / f"{profile}.elf"
        elf = kernel.read_bytes()
        assert digest(elf) == old["yield"]["media"]["kernel_sha256"]
        syscall = old["abi"]["generated_number"]
        assert syscall == -7 and not old["abi"]["mcs"]
        linked = linked_dispatch(kernel, elf, syscall)
        handler = probe["symbol"](kernel, "c_handle_syscall")
        assert handler == old["yield"]["handler_address"]
        evidence[profile], traces[profile] = {"linked": linked}, {}
        for case, skip in (("yield", False), ("no-syscall", True)):
            with TemporaryDirectory(prefix="llmlang-yield-dispatch-") as work:
                root = Path(work)
                iso, (before, after, resumed), media = probe["media"](grub, args, tools, root, kernel, syscall, skip)
                assert media == old[case]["media"]
                checkpoints = [("user_before", before), ("handler", handler), ("dispatcher", linked["entry"]),
                               ("yield_case", linked["branch"])]
                checkpoints += [(name, call["site"]) for name, call in linked["calls"].items()]
                checkpoints += [("user_after", after), ("user_resumed", resumed)]
                expected = [1, 9, 10] if skip else list(range(1, 11))
                states, raw = emulate(args, root, iso, tools, bochs["configuration"], checkpoints, expected,
                                      probe["register_snapshot"])
                for new, old_id in (("user_before", "1"), ("user_after", "3"), ("user_resumed", "4")):
                    assert old[case]["breakpoints"][old_id] == {
                        key: value for key, value in states[new].items() if key not in ("rax", "rdi")}
                if not skip:
                    assert states["dispatcher"]["rdi"] == syscall % (1 << 64)
                    assert states["yield_case"]["rax"] == linked["slot_index"]
                    tcb = states["tcbSchedDequeue"]["rdi"]
                    assert tcb > 1 << 63 and tcb == states["tcbSchedAppend"]["rdi"]
                evidence[profile][case], traces[profile][case] = {"media": media, "states": states}, raw
    args.raw.write_text(json.dumps(traces, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"pin": PIN, "inputs": pins, "tools": hashes, "profiles": evidence},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
