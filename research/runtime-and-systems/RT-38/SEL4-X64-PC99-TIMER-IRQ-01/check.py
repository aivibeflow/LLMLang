"""Replay an ordinary PC99 local APIC timer interrupt on the two exact images."""

import argparse
from copy import deepcopy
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
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
BOOT = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
PROFILES = ("upstream-default", "fastpath-disabled")
PROBE = 0x40000A
LOOP = (PROBE, PROBE + 2)
MARKER = 0x4C4C4D4C50433939
STEP_CONTROL = 32
IF = 1 << 9
GPRS = ("rax", "rbx", "rcx", "rdx", "rbp", "rsp", "rsi", "rdi", *(f"r{i}" for i in range(8, 16)))
FRAME = ("rip", "cs", "eflags", "rsp", "ss")


def sha(body):
    """Identify exact study inputs and tool artifacts."""
    return sha256(body).hexdigest()


def pinned_input(path, baseline):
    """Check local predecessor files against the immutable LLMLang revision."""
    relative = path.relative_to(ROOT)
    raw = subprocess.check_output(["git", "show", f"{baseline}:{relative}"], cwd=ROOT)
    assert path.read_bytes() == raw, relative
    return raw


def upstream_paths(args, upstream):
    """Verify the source blobs and independently derive the timer vector."""
    markers = {
        "include/plat/pc99/plat/machine.h": ("irq_timer                   = int_timer",),
        "src/arch/x86/kernel/apic.c": ("int_timer /* vector", "apic_khz * CONFIG_TIMER_TICK_MS"),
        "src/object/interrupt.c": ("case IRQTimer:", "timerTick();", "ackInterrupt(irq);"),
        "src/arch/x86/64/traps.S": ("INT_HANDLER_WITHOUT_ERR_CODE(9d,0)", "call    c_x64_handle_interrupt"),
        "src/arch/x86/64/c_traps.c": ("irqstack[1] = getRegister(cur_thread, NextIP);",
                                      "irqstack[5] = getRegister(cur_thread, SS);", '"iretq\\n"'),
    }
    tree = json.loads(args.tree.read_bytes())
    assert tree["sha"] == upstream and not tree["truncated"]
    pins = {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in markers}
    assert pins.keys() == markers.keys()
    source = {}
    with tarfile.open(args.archive, "r|gz") as stream:
        for member in stream:
            name = member.name.partition("/")[2]
            if name not in pins:
                continue
            raw = stream.extractfile(member).read()
            assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == pins[name]
            source[name] = raw.decode()
    assert source.keys() == pins.keys()
    for path, needles in markers.items():
        assert all(needle in source[path] for needle in needles), path
    machine = source["include/plat/pc99/plat/machine.h"]
    vector = int(re.search(r"\bint_timer\s+=\s+(\d+),", machine)[1])
    irq_base = int(re.search(r"^#define IRQ_INT_OFFSET (0x\w+)$", machine, re.M)[1], 16)
    return vector, {"vector": vector, "logical_irq": vector - irq_base, "git_blobs": pins}


def linked_sites(kernel, profile, vector):
    """Cross-check linked instruction bytes and file-backed execution segments."""
    raw = kernel.read_bytes()
    assert sha(raw) == profile["elf_sha256"]
    ident, kind, machine, _, _, phoff, _, _, _, phsize, count, *_ = struct.unpack_from("<16sHHIQQQIHHHHHH", raw)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and (kind, machine, phsize) == (2, 62, 56)
    loads = [struct.unpack_from("<IIQQQQQQ", raw, phoff + slot * phsize) for slot in range(count)]

    def disassemble(symbol):
        """Select one linked function and verify its decoded bytes against PT_LOAD."""
        result = subprocess.check_output(
            ["/usr/bin/objdump", "-w", "-d", f"--disassemble={symbol}", kernel], text=True)
        rows = []
        for pc, code, asm in re.findall(
            r"(?m)^([0-9a-f]+):\t([0-9a-f][0-9a-f](?: [0-9a-f][0-9a-f])*)\s*\t(.+)$", result
        ):
            pc, code = int(pc, 16), bytes.fromhex(code)
            (offset,) = (offset + pc - base for tag, flags, offset, base, _, size, _, _ in loads
                         if tag == 1 and flags & 1 and base <= pc and pc + len(code) <= base + size)
            assert raw[offset:offset + len(code)] == code
            rows.append({"pc": pc, "bytes": code.hex(), "asm": asm.strip(), "offset": offset})
        assert rows, symbol
        assert f'{rows[0]["pc"]:x} <{symbol}>:' in result
        return rows

    stub = disassemble(f"int_{vector:02x}")
    common = disassemble("handle_interrupt")
    dispatch = disassemble("c_x64_handle_interrupt")
    irq = disassemble("handleInterrupt")
    timer = disassemble("timerTick")
    restore = disassemble("restore_user_context")
    (return_site,) = [row for row in restore if row["bytes"] == "48cf" and row["asm"] == "iretq"]
    (timer_call,) = [row for row in irq if row["asm"].endswith("<timerTick>")]
    (dispatch_call,) = [row for row in common if row["asm"].endswith("<c_x64_handle_interrupt>")]
    (stub_jump,) = [row for row in stub if row["asm"].endswith("<handle_interrupt>")]
    assert stub[0]["bytes"] == "6a00"
    assert sum(row["bytes"] == (b"\x48\xc7\xc1" + vector.to_bytes(4, "little")).hex() for row in stub) == 2
    assert common[0]["bytes"] == "fc"
    return {"entry": stub[0], "entry_frame": stub[1], "common": common[0], "dispatch": dispatch[0],
            "timer": timer[0], "irq": irq[0],
            "iret": return_site, "stub_jump": stub_jump, "dispatch_call": dispatch_call, "timer_call": timer_call}


def simulate(args, tools, bochs, root, iso, sites, gate_addr, vector):
    """Run stock Bochs interrupt delivery using read-only debugger commands."""
    config = root / "pc99.bochsrc"
    config.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    rc = root / "observe.rc"
    snap = "r\ncreg\nsreg\n"
    rc.write_text(f"lbreak {PROBE:#x}\nc\n{snap}info idt {vector} {vector}\nx /4wx {gate_addr:#x}\n"
                  + "delete 1\n"
                  + "".join(f"lbreak {sites[name]['pc']:#x}\n"
                            for name in ("entry_frame", "dispatch", "irq", "timer", "iret"))
                  + f"step {STEP_CONTROL}\n{snap}c\n{snap}x /12wx rsp\n"
                  + f"c\n{snap}c\n{snap}c\n{snap}x /2wx rsp\n"
                  + f"c\n{snap}x /10wx rsp\nstep 1\n{snap}q\n")
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    driver = [str(tools["emulator"]), "-q", "-f", str(config), "-debugger", "-rc", str(rc)]
    answer = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"],
                            cwd=root, env=env, input="", text=True, capture_output=True, timeout=85)
    assert answer.returncode == 0 and not answer.stderr, (answer.returncode, answer.stderr, answer.stdout[-5000:])
    serial = (root / "serial.log").read_text()
    assert "Loading pinned source boot fixture" in serial and "Loader returned" not in serial
    return answer.stdout


def registers(block):
    """Decode a complete sampled register bundle from Bochs text."""
    result = {}
    for name in (*GPRS, "rip"):
        (value,) = re.findall(rf"^{name} *: ([0-9a-f_]+)$", block, re.M)
        result[name] = int(value.replace("_", ""), 16)
    for name, pattern in {"eflags": r"^eflags: 0x([0-9a-f]+):",
                          "cr3": r"^CR3=0x([0-9a-f]+)\b",
                          "cr4": r"^CR4=0x([0-9a-f]+)\b"}.items():
        (value,) = re.findall(pattern, block, re.M)
        result[name] = int(value, 16)
    for name in ("cs", "ss"):
        ((segment, attributes),) = re.findall(rf"^{name}:0x([0-9a-f]+), dh=0x([0-9a-f]+),", block, re.M)
        result[name] = int(segment, 16)
        result[name + "_dpl"] = int(attributes, 16) >> 13 & 3
    ((base, limit),) = re.findall(r"^idtr:base=(0x[0-9a-f]+), limit=(0x[0-9a-f]+)$", block, re.M)
    result["idt_base"], result["idt_limit"] = int(base, 16), int(limit, 16)
    return result


def memory(block, address, count):
    """Read consecutive 32-bit lanes at the expected address and enforce complete extent."""
    lanes = []
    for base, words in re.findall(
        r"^(0x[0-9a-f]+) <bogus\+\s+\d+>:\s*((?:0x[0-9a-f]{8}[ \t]*)+)$", block, re.M
    ):
        assert int(base, 16) == address + 4 * len(lanes)
        lanes.extend(int(word, 16) for word in words.split())
    assert len(lanes) == count, block[-1800:]
    return lanes


def parse(output, sites, vector, gate):
    """Extract stable checkpoints and distinct raw gate, hardware frame and return frame."""
    start = output.index("(0) Breakpoint 1,")
    trace = output[start:]
    breaks = [(int(index), int(pc, 16)) for index, pc in
              re.findall(r"(?m)^\(0\) Breakpoint (\d+), (0x[0-9a-f]+) in", trace)]
    assert breaks == list(enumerate([PROBE, *(sites[name]["pc"] for name in
                                              ("entry_frame", "dispatch", "irq", "timer", "iret"))], 1)), breaks
    pieces = re.split(r"(?m)^Next at t=(\d+)\n", trace)
    labels = ("user", "short_control", "irq_entry", "dispatch", "irq", "timer", "iret", "resumed_user")
    times = list(map(int, pieces[1::2]))
    assert times == sorted(set(times)) and len(times) == len(labels)
    blocks = dict(zip(labels, pieces[2::2], strict=True))
    states = {name: registers(block) | {"ticks": ticks}
              for (name, block), ticks in zip(blocks.items(), times, strict=True)}
    advertised = re.search(rf"^IDT\[{vector:#x}\]=64-Bit Interrupt Gate target=(0x[0-9a-f]+):([0-9a-f]+), DPL=0$",
                           blocks["user"], re.M)
    assert advertised
    assert f"; {sites['iret']['bytes']}" in blocks["iret"]
    return {"states": states, "idt_dwords": memory(blocks["user"], gate, 4),
            "idtr_disassembly": [int(advertised[1], 16), int(advertised[2], 16)],
            "entry_dwords": memory(blocks["irq_entry"], states["irq_entry"]["rsp"], 12),
            "timer_return": memory(blocks["timer"], states["timer"]["rsp"], 2),
            "iret_dwords": memory(blocks["iret"], states["iret"]["rsp"], 10)}, trace.splitlines()


def frame(lanes):
    """Decode 32-bit readback lanes as little-endian 64-bit frame words."""
    return [low | high << 32 for low, high in zip(lanes[::2], lanes[1::2], strict=True)]


def match(observed, sites, vector, irq, gate, prior_user):
    """Independently decode the IDT gate and check the interrupted-context projection."""
    states = observed["states"]
    labels = ("user", "short_control", "irq_entry", "dispatch", "irq", "timer", "iret", "resumed_user")
    user, short, entry, dispatch, handler, timer, iret, resumed = (states[name] for name in labels)
    low, cs, ist, attr, middle, high, reserved = struct.unpack("<HHBBHII", struct.pack("<4I", *observed["idt_dwords"]))
    entry_pc = low | middle << 16 | high << 32
    assert [cs, entry_pc] == observed["idtr_disassembly"] == [8, sites["entry"]["pc"]]
    assert (ist, attr, reserved) == (1, 0x8E, 0)
    assert user["idt_base"] + 16 * vector == gate and 16 * vector + 15 <= user["idt_limit"]
    assert all(state["idt_base"] == user["idt_base"] and state["idt_limit"] == user["idt_limit"]
               for state in states.values())
    assert all(user[name] == prior_user[name] for name in ("rip", "cs", "r15", "cr3", "cr4"))
    assert user["r15"] == MARKER and user["cs_dpl"] == user["ss_dpl"] == 3
    assert user["eflags"] & IF and user["cr3"] & 0xFFF == 1 and user["cr4"] & (1 << 17)
    assert short["ticks"] - user["ticks"] == STEP_CONTROL and short["rip"] in LOOP
    assert all(short[name] == user[name] for name in (*GPRS, "cs", "ss", "eflags", "cr3"))
    for name, actual in (("entry_frame", entry), ("dispatch", dispatch), ("irq", handler),
                         ("timer", timer), ("iret", iret)):
        assert actual["rip"] == sites[name]["pc"], name
        assert actual["cs"] == cs and actual["cs_dpl"] == 0 and not actual["eflags"] & IF
    assert entry["rip"] == sites["entry"]["pc"] + 2 and entry["cr3"] == user["cr3"] == iret["cr3"]
    assert dispatch["cr3"] == handler["cr3"] == timer["cr3"] and dispatch["cr3"] & 4095 == 0
    assert dispatch["cr3"] != user["cr3"]
    assert dispatch["rdi"] == vector and dispatch["rsi"] == 0 and handler["rdi"] == irq
    call = sites["timer_call"]
    assert frame(observed["timer_return"]) == [call["pc"] + len(bytes.fromhex(call["bytes"]))]
    dummy, *issued = frame(observed["entry_dwords"])
    returning = frame(observed["iret_dwords"])
    assert dummy == 0 and issued == returning and iret["rsp"] == entry["rsp"] + 8
    expected = [resumed[name] for name in FRAME]
    assert issued == expected and issued[0] in LOOP
    assert resumed["ticks"] == iret["ticks"] + 1 and resumed["cr3"] == user["cr3"]
    assert (resumed["cs"] & 3, resumed["ss"] & 3, resumed["cs_dpl"], resumed["ss_dpl"]) == (3, 3, 3, 3)
    assert all(resumed[name] == user[name] for name in (*GPRS, "cs", "ss", "eflags"))
    observed["gate_decoded"] = {"selector": cs, "target": entry_pc, "ist": ist, "attributes": attr}
    observed["frame_decoded"] = dict(zip(FRAME, issued, strict=True))


def refusal_controls(observed, sites, vector, irq, gate, prior_user):
    """Require raw-gate, dispatcher and frame mutations to fail without touching the guest."""
    controls = ("wrong-gate-offset", "wrong-gate-type", "wrong-vector", "changed-return-rip", "changed-return-if")
    refused = {}
    for label in controls:
        record = deepcopy(observed)
        if label == "wrong-gate-offset":
            record["idt_dwords"][0] ^= 1
        elif label == "wrong-gate-type":
            record["idt_dwords"][1] ^= 1 << 8
        elif label == "wrong-vector":
            record["states"]["dispatch"]["rdi"] ^= 1
        elif label == "changed-return-rip":
            record["iret_dwords"][0] ^= 2
        elif label == "changed-return-if":
            record["iret_dwords"][4] ^= IF
        try:
            match(record, sites, vector, irq, gate, prior_user)
        except AssertionError:
            refused[label] = "refused"
        else:
            raise AssertionError(label)
    return refused


def main():
    """Run both stock images with archived media and tool identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    raw_protocol = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(raw_protocol)
    files = [folder / "evidence.json" for folder in (BOCHS, BOOT, BUILD)]
    files.extend([BOOT / "check.py", BOCHS / "check.py", XSAVE / "check.py", BOCHS / "raw-observation.json"])
    files.extend(BOOT / name for name in ("early.cfg", "probe.S", "probe.ld"))
    identities = {str(path.relative_to(ROOT)): sha(pinned_input(path, protocol["baseline"])) for path in files}
    vector, sources = upstream_paths(args, protocol["upstream"])
    assert vector == 0x9D
    prior = json.loads((BOCHS / "evidence.json").read_bytes())
    prior_raw = json.loads((BOCHS / "raw-observation.json").read_bytes())["seed_37"]
    built = json.loads((BUILD / "evidence.json").read_bytes())["profiles"]
    grub, bochs, xsave = (runpy.run_path(str(directory / "check.py")) for directory in (BOOT, BOCHS, XSAVE))
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "objdump")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    tool_files = [*tools.values(), *sorted((args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")
                                         .glob("libbx_*.so.0.0.0"))]
    tool_hash = {path.name: sha(path.read_bytes()) for path in tool_files}
    assert all(prior["tool_artifacts"][name] == digest for name, digest in tool_hash.items() if name != "objdump")
    raw, results = {}, {}
    for name in PROFILES:
        kernel = args.images / f"{name}.elf"
        sites = linked_sites(kernel, built[name], vector)
        old = prior["results"][name]
        before = "\n".join(prior_raw[name]["debugger_breakpoint_and_registers"])
        idt = int(re.search(r"^idtr:base=(0x[0-9a-f]+),", before, re.M)[1], 16)
        gate = idt + 16 * vector
        with TemporaryDirectory(prefix="timer-study-", dir=args.scratch) as directory:
            root = Path(directory)
            iso, media = xsave["sparse_media"](grub, tools, args, root, kernel)
            assert media == old["media"]
            output = simulate(args, tools, bochs, root, iso, sites, gate, vector)
            observed, raw[name] = parse(output, sites, vector, gate)
            match(observed, sites, vector, sources["logical_irq"], gate, old["registers"])
            refused = refusal_controls(observed, sites, vector, sources["logical_irq"], gate, old["registers"])
            results[name] = {"sites": sites, "gate": gate, "media": media, "observed": observed,
                             "record_controls": refused}
    args.raw.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"protocol_sha256": sha(raw_protocol), "checker_sha256": sha(Path(__file__).read_bytes()),
                      "baseline": protocol["baseline"], "upstream": protocol["upstream"],
                      "sources": sources, "tools_sha256": tool_hash,
                      "pinned_inputs": identities, "profiles": results, "python": platform.python_version()},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
