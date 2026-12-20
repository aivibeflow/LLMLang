"""Observe stock PC99 bootstrap from EFER.LME to the first higher-half instruction."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import struct
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
ELF = RT / "SEL4-X64-YIELD-DISPATCH-01"


def sha(data):
    """Identify immutable artifact bytes."""
    return sha256(data).hexdigest()


def validate_source(args, protocol):
    """Accept only the preregistered ordinary boot assembly and its pinned neighbors."""
    assert sha(args.archive.read_bytes()) == protocol["source_archive_sha256"]
    data = args.tree.read_bytes()
    assert sha(data) == protocol["source_tree_sha256"]
    tree = json.loads(data)
    pins = protocol["source_blobs"]
    assert tree["sha"] == protocol["upstream"] and not tree["truncated"]
    assert {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in pins} == pins
    with tarfile.open(args.archive, "r:gz") as package:
        for name, digest in pins.items():
            file = package.extractfile(f"seL4-{protocol['upstream']}/{name}").read()
            assert sha1(f"blob {len(file)}\0".encode() + file).hexdigest() == digest
            if name.endswith("/head.S"):
                body = file.decode()
                assert "movl $boot_pml4, %eax" in body and "movl $IA32_EFER_MSR, %ecx" in body
                assert "ljmp $8, $_start64" in body and "movabs $_entry_64, %rax" in body


def linked_layout(kernel, expected, elf_assertions):
    """Bind mode changes and physical first-fetch origin to unmodified ELF bytes."""
    elf = kernel.read_bytes()
    assert sha(elf) == expected["elf_sha256"]
    raw_symbols = subprocess.check_output(["/usr/bin/nm", "-n", kernel], text=True)
    symbols = {name: int(at, 16) for at, name in re.findall(r"(?m)^([0-9a-f]+) \w (\w+)$", raw_symbols)}

    def code(symbol, mode):
        """Disassemble a linked boot region in its declared instruction width."""
        return subprocess.check_output(
            ["/usr/bin/objdump", "-wD", "-m", mode, f"--disassemble={symbol}", kernel], text=True)

    def site(listing, opcode, mnemonic):
        """Match a unique instruction and check its bytes in the containing ELF segment."""
        at, written = re.search(rf"(?m)^\s*([0-9a-f]+):\s+({opcode})\s+{mnemonic}$", listing).groups()
        pc, data = int(at, 16), bytes.fromhex(written)
        assert elf_assertions["loaded_bytes"](elf, pc, len(data)) == data
        return pc

    enable = code("enable_x64_mode", "i386")
    wrmsr = site(enable, "0f 30", "wrmsr")
    set_pg = site(enable, "0f 22 c0", r"mov\s+%eax,%cr0")
    start = code("_start", "i386")
    far = site(start, r"ea (?:[a-f0-9]{2} ){5}[a-f0-9]{2}", r"ljmp\s+\$0x8,\$0x[0-9a-f]+")
    identity = symbols["_start64"]
    high = symbols["_entry_64"]
    jump_bytes = elf_assertions["loaded_bytes"](elf, far, 7)
    assert struct.unpack_from("<IH", jump_bytes, 1) == (identity, 8)
    switch = elf_assertions["loaded_bytes"](elf, identity, 12)
    assert switch[:2] == b"\x48\xb8" and switch[10:] == b"\xff\xe0"
    assert int.from_bytes(switch[2:10], "little") == high
    count = 16
    view = elf_assertions["loaded_bytes"](elf, high, count)
    phoff = struct.unpack_from("<Q", elf, 32)[0]
    size, count_ph = struct.unpack_from("<HH", elf, 54)
    assert size == 56
    headers = [struct.unpack_from("<II6Q", elf, phoff + size * n) for n in range(count_ph)]
    offset, load_vaddr, load_paddr, file_bytes = next(
        (at, vaddr, paddr, length) for kind, flags, at, vaddr, paddr, length, _, _ in headers
        if kind == 1 and flags & 1 and vaddr <= high <= vaddr + length - count)
    physical = load_paddr + (high - load_vaddr)
    assert view == elf[offset + (high - load_vaddr):offset + (high - load_vaddr) + count]
    pml4, pdpt, pd = (symbols[name] for name in ("boot_pml4", "boot_pdpt", "_boot_pd"))
    assert all(addr % 4096 == 0 for addr in (pml4, pdpt, pd))
    addresses = {pml4 + 8 * ((a >> 39) & 511) for a in (identity, high)}
    addresses |= {pdpt + 8 * ((a >> 30) & 511) for a in (identity, high)}
    addresses |= {pd + 8 * ((a >> 21) & 511) for a in (identity, high)}
    return {"wrmsr": wrmsr, "set_pg": set_pg, "far": far, "identity": identity, "high": high,
            "pml4": pml4, "pdpt": pdpt, "pd": pd, "read_words": sorted(addresses),
            "physical": physical, "first_16_bytes": view.hex(),
            "load": {"offset": offset, "vaddr": load_vaddr, "paddr": load_paddr, "bytes": file_bytes},
            "far_bytes": jump_bytes.hex(), "identity_bytes": switch.hex()}


def monitor(args, tools, bochs, root, iso, linked):
    """Read the stock boot transitions, five physical PTE words and the target instruction bytes."""
    cfg, rc = root / "pc99.bochsrc", root / "observe.rc"
    cfg.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    snap = ["r", "creg", "sreg"]
    commands = []
    for number, label in enumerate(("wrmsr", "set_pg", "far"), start=1):
        commands.extend((f"lbreak {linked[label]:#x}", "c", *snap, f"delete {number}", "step 1", *snap))
    commands.extend((f"lbreak {linked['high']:#x}", "c", *snap))
    commands.extend(f"xp /2wx {addr:#x}" for addr in linked["read_words"])
    commands.extend((f"xp /4wx {linked['physical']:#x}", "delete 4", "step 1", *snap, "q", ""))
    rc.write_text("\n".join(commands))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    reply = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"],
                           cwd=root, env=env, input="", text=True, capture_output=True, timeout=90)
    assert reply.returncode == 0 and not reply.stderr, (reply.stderr, reply.stdout[-5000:])
    assert "Loading pinned source boot fixture" in (root / "serial.log").read_text()
    start = re.search(r"(?m)^\(0\) Breakpoint 1, ", reply.stdout).start()
    trace = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", reply.stdout[start:])
    return trace.splitlines()


def main():
    """Replay source-checked early mode transitions in both existing ELF images."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    proto_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(proto_raw)
    retirement_raw = (HERE / "retirement-protocol.json").read_bytes()
    assert json.loads(retirement_raw)["original_protocol_sha256"] == sha(proto_raw)
    for path, digest in protocol["inputs"].items():
        assert sha((RT / path).read_bytes()) == digest, path
    validate_source(args, protocol)
    bochs, grub, xsave, elf = (runpy.run_path(str(path / "check.py")) for path in (BOOT, GRUB, XSAVE, ELF))
    prior = json.loads((BOOT / "evidence.json").read_bytes())
    build = json.loads((BUILD / "evidence.json").read_bytes())["profiles"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    tool_hashes = {path.name: sha(path.read_bytes()) for path in (*tools.values(), *plugins)}
    assert all(prior["tool_artifacts"][name] == digest for name, digest in tool_hashes.items()
               if name not in ("nm", "objdump"))
    results = {}
    for name in protocol["profiles"]:
        kernel = args.images / f"{name}.elf"
        linked = linked_layout(kernel, build[name], elf)
        with TemporaryDirectory(prefix="pc99-long-mode-") as temp:
            root = Path(temp)
            iso, media = xsave["sparse_media"](grub, tools, args, root, kernel)
            assert media == prior["results"][name]["media"]
            trace = monitor(args, tools, bochs, root, iso, linked)
        results[name] = {"linked": linked, "media": media, "trace": trace}
    record = {"protocol_sha256": sha(proto_raw), "retirement_protocol_sha256": sha(retirement_raw),
              "tool_artifacts": tool_hashes, "runs": results}
    args.raw.write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
