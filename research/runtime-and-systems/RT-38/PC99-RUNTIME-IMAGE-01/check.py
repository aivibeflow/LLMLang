"""Bind ordinary Yield-time live kernel sections to exact ELF bytes and physical mappings."""

import argparse
import base64
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import struct
import subprocess
from tempfile import TemporaryDirectory
import zlib

import pexpect

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
YIELD = RT / "SEL4-X64-BOCHS-YIELD-01"
DISPATCH = RT / "SEL4-X64-YIELD-DISPATCH-01"
LOADER = RT / "SEL4-X64-LOADER-MATERIAL-01"
MASK = (1 << 52) - 4096


def sha(data):
    """Identify immutable consumed bytes."""
    return sha256(data).hexdigest()


def sections(path, data, loads):
    """Decode exact ELF section bounds and cross-check GNU readelf and program mappings."""
    elf = struct.unpack_from("<16sHHIQQQIHHHHHH", data)
    table, size, count, names = elf[6], elf[11], elf[12], elf[13]
    assert size == 64
    entries = [struct.unpack_from("<IIQQQQIIQQ", data, table + num * size) for num in range(count)]
    string_start, string_size = entries[names][4:6]
    strings = data[string_start:string_start + string_size]
    visible = subprocess.check_output(["/usr/bin/readelf", "-WS", path], text=True)
    found = {}
    for at, typ, flags, va, offset, length, *_ in entries:
        end = strings.index(0, at)
        name = strings[at:end].decode("ascii")
        if name not in (".text", ".rodata"):
            continue
        assert typ == 1 and flags == (6 if name == ".text" else 2) and length > 0
        match = re.search(rf"(?m)^\s*\[\s*\d+\]\s+{re.escape(name)}\s+PROGBITS\s+(\w+)\s+(\w+)\s+(\w+)", visible)
        assert match and tuple(int(item, 16) for item in match.groups()) == (va, offset, length)
        segment, = [row for row in loads if row["virtual"] <= va and va + length <= row["virtual"] + row["file_bytes"]]
        delta = va - segment["virtual"]
        assert segment["offset"] + delta == offset
        found[name] = {"virtual": va, "physical": segment["physical"] + delta, "offset": offset,
                       "length": length, "sha256": sha(data[offset:offset + length])}
    assert set(found) == {".text", ".rodata"}
    return found


def pages(regions):
    """Enumerate the exact 4-KiB virtual subpages that intersect the selected bytes."""
    return sorted({address for part in regions.values() for address in
                   range(part["virtual"] & ~4095, part["virtual"] + part["length"], 4096)})


def decoder(line):
    """Read an addressed physical pair of 32-bit lanes from the observer."""
    match = re.search(r"(?m)^(0x[0-9a-f]+) <bogus\+\s+0>:\s*(0x[0-9a-f]+)\s+(0x[0-9a-f]+)\s*$", line)
    assert match, line
    return int(match[1], 16), int(match[2], 16) | int(match[3], 16) << 32


def observe(args, tools, root, iso, image, config, parse_regs):
    """Read linked virtual ranges and independent physical page-table words while paused."""
    cfg = root / "pc99.bochsrc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    prompt = r"<bochs:\d+> "
    pages_seen, trace, physical = {}, {}, {}
    with pexpect.spawn(str(tools["emulator"]), ["-q", "-f", str(cfg), "-debugger"], cwd=root,
                       env=env, encoding="utf-8", echo=False, timeout=85) as child:
        assert child.expect([prompt, pexpect.EOF, pexpect.TIMEOUT]) == 0
        def command(line, closing=False):
            """Send a read-only debugger command or continue normal guest execution."""
            child.sendline(line)
            result = child.expect([prompt, pexpect.EOF, pexpect.TIMEOUT])
            assert result == (1 if closing else 0), (line, child.before[-2800:])
            cleaned = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", child.before.replace("\r", ""))
            return re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", cleaned).strip()

        def snapshot(address):
            """Continue to the next pinned stage and preserve the raw register state."""
            command(f"lbreak {address:#x}")
            result = "\n".join(command(cmd) for cmd in ("c", "r", "creg", "sreg"))
            assert f"0x{address:016x} in" in result and parse_regs(result)["rip"] == address
            return result

        trace["dispatcher"] = snapshot(image["dispatcher"])
        regs = parse_regs(trace["dispatcher"])
        assert regs["cr4"] & (1 << 5) and regs["cr0"] & (1 << 31) and not regs["cs"] & 3
        for name, part in image["sections"].items():
            command(f'writemem "{name[1:]}.bin" {part["virtual"]:#x} {part["length"]:#x}')
        for va in pages(image["sections"]):
            pages_seen[hex(va)] = command(f"page {va:#x}")
            table = regs["cr3"] & MASK
            for shift in (39, 30, 21, 12):
                entry = table + ((va >> shift) & 511) * 8
                if entry not in physical:
                    physical[entry] = command(f"xp /2wx {entry:#x}")
                address, word = decoder(physical[entry])
                assert address == entry and word & 1
                table = word & MASK
                if shift in (30, 21) and word & 0x80:
                    break
        command("delete 1")
        trace["user_resumed"] = snapshot(image["user_resumed"])
        command("q", closing=True)
    buffers = {}
    for name in image["sections"]:
        raw = (root / f"{name[1:]}.bin").read_bytes()
        buffers[name] = base64.b64encode(zlib.compress(raw, level=9)).decode()
    return {"stages": trace, "page_output": pages_seen, "physical_words": {hex(k): v for k, v in physical.items()},
            "section_bytes_zlib_base64": buffers}


def main():
    """Verify the exact prior subjects and acquire post-boot material observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("images", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    assert all(sha((RT / path).read_bytes()) == digest for path, digest in PROTOCOL["inputs"].items())
    boot, grub, probe, elf = [runpy.run_path(str(p)) for p in
        (BOOT / "check.py", GRUB / "check.py", YIELD / "check.py", RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py")]
    prior_probe = json.loads((YIELD / "evidence.json").read_bytes())
    prior_dispatch = json.loads((DISPATCH / "evidence.json").read_bytes())["profiles"]
    prior_loader = json.loads((LOADER / "evidence.json").read_bytes())["profiles"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    identity = {p.name: sha(p.read_bytes()) for p in tools.values()}
    assert identity == prior_probe["tool_hashes"]
    results = {}
    with TemporaryDirectory(prefix="rt38-runtime-image-") as directory:
        for name, (path, data, _) in elf["profiles"](args.images).items():
            root = Path(directory) / name
            root.mkdir()
            old = prior_probe["results"][name]
            iso, (_, _, resumed), media = probe["media"](grub, args, tools, root, path, old["abi"]["generated_number"], False)
            assert media == old["yield"]["media"] == prior_dispatch[name]["yield"]["media"]
            assert media["kernel_sha256"] == prior_loader[name]["media"]["kernel_sha256"]
            loads = elf["loads"](data)
            for actual, handoff in zip(loads, prior_loader[name]["segments"], strict=True):
                assert all(handoff[key] == value for key, value in actual.items())
            regions = sections(path, data, loads)
            dispatcher = probe["symbol"](path, "handleSyscall")
            assert dispatcher == prior_dispatch[name]["linked"]["entry"]
            assert regions[".text"]["virtual"] <= dispatcher < regions[".text"]["virtual"] + regions[".text"]["length"]
            image = {"media": media, "dispatcher": dispatcher, "user_resumed": resumed, "sections": regions}
            results[name] = image | observe(args, tools, root, iso, image, boot["configuration"], probe["register_snapshot"])
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "tools": identity,
                                    "profiles": results}, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
