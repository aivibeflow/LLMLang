"""Capture the exact ordinary PC99 root image materialization and relocation."""

import argparse
from base64 import b64encode
from gzip import compress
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
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
MEDIA = RT / "PC99-TWO-READY-QUEUE-01"
ELF = RT / "SEL4-X64-YIELD-DISPATCH-01"

ENV = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin"}
PAGE = 0x1000


def sha(data):
    """Identify exact executable, boot-media and memory bytes."""
    return sha256(data).hexdigest()


def validate_source(args, protocol):
    """Bind the source explanation for zeroing, file copy and relocation to exact blobs."""
    assert sha(args.archive.read_bytes()) == protocol["source_archive_sha256"]
    tree = args.tree.read_bytes()
    assert sha(tree) == protocol["source_tree_sha256"]
    manifest = json.loads(tree)
    pins = protocol["source_blobs"]
    assert not manifest["truncated"] and manifest["sha"] == protocol["upstream"]
    assert {row["path"]: row["sha"] for row in manifest["tree"] if row["path"] in pins} == pins
    content = {}
    with tarfile.open(args.archive, "r:gz") as tar:
        for name, digest in pins.items():
            raw = tar.extractfile(f"seL4-{protocol['upstream']}/{name}").read()
            assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == digest
            content[name] = raw.decode()
    loader = content["src/arch/x86/kernel/elf.c"]
    assert "phdr[i].p_vaddr + offset" in loader and "len = phdr[i].p_filesz;" in loader
    assert "memcpy((void *)dst, (char *)src, len);" in loader
    startup = content["src/arch/x86/kernel/boot_sys.c"]
    assert re.search(r"memzero\(\s*\(void \*\)boot_state.ui_info.p_reg.start,\s*"
                     r"boot_state.ui_info.p_reg.end - boot_state.ui_info.p_reg.start\s*\);", startup)
    assert "elf_load(elf_file, boot_state.ui_info.pv_offset);" in startup
    assert "ui_p_regs.start = boot_state.ki_p_reg.end;" in startup
    assert "memcpy((void *)ui_p_regs.start, (void *)mods_end_paddr, ui_p_regs.end - ui_p_regs.start);" in startup


def fixture(root, tools):
    """Build a normal two-segment ELF and derive the ranges by independent binutils metadata."""
    obj, image = root / "root.o", root / "root.elf"
    subprocess.run([tools["as"], "--64", HERE / "probe.S", "-o", obj], env=ENV, check=True)
    subprocess.run([tools["ld"], "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                    "-T", HERE / "probe.ld", "-o", image, obj], env=ENV, check=True)
    report = subprocess.check_output([tools["readelf"], "-Wl", image], env=ENV, text=True)
    entry = int(re.search(r"Entry point (0x[0-9a-f]+)", report)[1], 16)
    rows = re.findall(r"(?m)^\s+LOAD\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+)\s+"
                      r"(0x[0-9a-f]+)\s+(0x[0-9a-f]+)", report)
    segments = [tuple(int(value, 16) for value in row) for row in rows]
    assert len(segments) == 2 and [row[1] for row in segments] == [0x400000, 0x402000]
    first = segments[0][1]
    end = (max(row[1] + row[4] for row in segments) + PAGE - 1) & -PAGE
    assert segments[1][4] - segments[1][3] > PAGE
    symbols = subprocess.check_output([tools["nm"], "-n", image], env=ENV, text=True)
    marker = int(re.search(r"(?m)^([0-9a-f]+) T loaded$", symbols)[1], 16)
    return image, {"elf_entry": entry, "fixture_breakpoint": marker, "start": first, "end": end, "segments": segments}


def linked(kernel, expected, tools, elf):
    """Locate the loader call, return and relocation loop exit in the unchanged kernel."""
    binary = kernel.read_bytes()
    assert sha(binary) == expected["elf_sha256"]
    dis = subprocess.check_output([tools["objdump"], "-wd", "--disassemble=boot_sys", kernel], text=True)
    at, op, target = re.search(r"(?m)^([a-f0-9]+):\s+(e8 (?:[a-f0-9]{2} ){3}[a-f0-9]{2})\s+call\s+"
                               r"([a-f0-9]+) <elf_load>$", dis).groups()
    call, target = int(at, 16), int(target, 16)
    raw = bytes.fromhex(op)
    assert elf["loaded_bytes"](binary, call, 5) == raw
    assert call + 5 + int.from_bytes(raw[1:], "little", signed=True) == target
    relocation = re.search(r"(?m)^([a-f0-9]+):.*mov\s+%dl,-0x1\(%rax,%rcx,1\)\n"
                           r"[a-f0-9]+:.*cmp\s+%r11,%rax\n"
                           r"[a-f0-9]+:.*jne\s+[a-f0-9]+ <boot_sys\+0x[0-9a-f]+>\n"
                           r"([a-f0-9]+):.*mov\s+%rsi,%rax$", dis)
    store, after_copy = (int(value, 16) for value in relocation.groups())
    assert call < store < after_copy and elf["loaded_bytes"](binary, store, 4) == bytes.fromhex("885408ff")
    assert elf["loaded_bytes"](binary, after_copy, 3) == bytes.fromhex("4889f0")
    off = struct.unpack_from("<Q", binary, 32)[0]
    size, count = struct.unpack_from("<HH", binary, 54)
    assert size == 56
    headers = [struct.unpack_from("<II6Q", binary, off + size * i) for i in range(count)]
    last_loaded = max(paddr + memsz for kind, _, _, _, paddr, _, memsz, _ in headers if kind == 1)
    kernel_end = (last_loaded + PAGE - 1) & -PAGE
    symbols = subprocess.check_output([tools["nm"], "-n", kernel], text=True)
    virtual_end = int(re.search(r"(?m)^([a-f0-9]+) B ki_end$", symbols)[1], 16)
    kernel_offset = int(re.search(r"(?m)^([a-f0-9]+) A KERNEL_OFFSET$", symbols)[1], 16)
    assert virtual_end - kernel_offset == kernel_end
    return {"elf_call": call, "elf_load": target, "elf_return": call + 5, "load_call_bytes": raw.hex(),
            "relocation_store": store, "after_copy": after_copy, "kernel_end": kernel_end}


def record_blob(path):
    """Retain complete readout bytes in a portable deterministic compact representation."""
    raw = path.read_bytes()
    return {"bytes": len(raw), "sha256": sha(raw), "gzip_base64": b64encode(compress(raw, mtime=0)).decode()}


def capture(args, tools, bochs, root, iso, layout, scope, compact_length):
    """Read the compact module and each full image span across the normal boot steps."""
    cfg, rc = root / "pc99.bochsrc", root / "observe.rc"
    cfg.write_text(bochs["configuration"](tools["bios"], tools["vga"], iso, root))
    snap = ["r", "creg", "sreg"]
    first, end = layout["start"], layout["end"]
    length = end - first
    plan = [
        (scope["elf_call"], [f'writemem "module.bin" rdi {compact_length:#x}',
                             f'writemem "staging-zero.bin" rsi+{first:#x} {length:#x}']),
        (scope["elf_return"], [f'writemem "staged.bin" rsi+{first:#x} {length:#x}']),
        (scope["after_copy"], [f'writemem "relocated.bin" rsi {length:#x}',
                               *(f"page {scope['kernel_end'] + n:#x}" for n in range(0, length, PAGE))]),
        (layout["elf_entry"], [f'writemem "user.bin" {first:#x} {length:#x}',
                               *(f"page {p:#x}" for p in range(first, end, PAGE))]),
        (layout["fixture_breakpoint"], []),
    ]
    commands = []
    for i, (at, reads) in enumerate(plan, 1):
        commands.extend((f"lbreak {at:#x}", "c", *snap, *reads, f"delete {i}"))
    rc.write_text("\n".join([*commands, "q", ""]))
    env = ENV | {"BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    reply = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"],
                           cwd=root, env=env, input="", text=True, capture_output=True, timeout=95)
    assert reply.returncode == 0 and not reply.stderr, (reply.stderr, reply.stdout[-5500:])
    assert "Loading pinned source boot fixture" in (root / "serial.log").read_text()
    start = re.search(r"(?m)^\(0\) Breakpoint 1, ", reply.stdout).start()
    trace = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", reply.stdout[start:]).splitlines()
    return trace, {path.stem: record_blob(path) for path in sorted(root.glob("*.bin"))}


def main():
    """Reproduce the same isolated sparse root-module fixture on both exact kernels."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    proto_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(proto_raw)
    for path, digest in protocol["inputs"].items():
        assert sha((RT / path).read_bytes()) == digest, path
    validate_source(args, protocol)
    bochs, media, elf = (runpy.run_path(str(path / "check.py")) for path in (BOOT, MEDIA, ELF))
    old = json.loads((BOOT / "evidence.json").read_bytes())["tool_artifacts"]
    kernels = json.loads((BUILD / "evidence.json").read_bytes())["profiles"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump", "readelf")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    hashes = {path.name: sha(path.read_bytes()) for path in (*tools.values(), *plugins)}
    assert all(old[name] == digest for name, digest in hashes.items() if name not in ("nm", "objdump", "readelf"))
    results = {}
    with TemporaryDirectory(prefix="pc99-root-elf-") as temp:
        work = Path(temp)
        image, bounds = fixture(work, tools)
        for name in protocol["profiles"]:
            kernel = args.images / f"{name}.elf"
            scope = linked(kernel, kernels[name], tools, elf)
            root = work / name
            root.mkdir()
            iso, ids = media["media"](root, args, tools, kernel, image)
            trace, blobs = capture(args, tools, bochs, root, iso, bounds, scope, image.stat().st_size)
            results[name] = {"linked": scope, "media": ids, "trace": trace, "blobs": blobs}
    result = {"protocol_sha256": sha(proto_raw), "tools_sha256": hashes, "layout": bounds, "runs": results}
    args.raw.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
