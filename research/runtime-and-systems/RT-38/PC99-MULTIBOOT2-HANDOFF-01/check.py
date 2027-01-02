"""Observe and reconcile the Multiboot2 information block and module at PC99 entry."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import select
from shlex import join
import struct
import subprocess
from tempfile import TemporaryDirectory
from threading import Event
from time import monotonic

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
LOAD = RT / "SEL4-X64-LOADER-MATERIAL-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"


def digest(data):
    """Identify a byte-for-byte observation or input."""
    return sha256(data).hexdigest()


def decode(data):
    """Decode framing, the module and the memory map independently of seL4."""
    assert len(data) >= 8, "information extent"
    total, reserved = struct.unpack_from("<II", data)
    assert 16 <= total <= len(data) and total % 8 == 0, "information extent"
    assert reserved == 0, "information reserved"
    tags, modules, maps = [], [], []
    offset = 8
    while offset < total:
        assert offset + 8 <= total, "tag header extent"
        kind, size = struct.unpack_from("<II", data, offset)
        end = offset + size
        aligned_end = (end + 7) & ~7
        assert size >= 8 and aligned_end <= total, "tag extent"
        tags.append({"offset": offset, "type": kind, "bytes": size})
        if kind == 0:
            assert size == 8 and end == total, "terminator shape"
            break
        if kind == 3:
            assert size >= 17, "module shape"
            start, stop = struct.unpack_from("<II", data, offset + 8)
            command = data[offset + 16:end]
            assert command.endswith(b"\x00") and b"\x00" not in command[:-1], "module text"
            modules.append({"start": start, "end": stop, "command": command[:-1].decode("ascii")})
        if kind == 6:
            assert size >= 40, "memory map shape"
            stride, version = struct.unpack_from("<II", data, offset + 8)
            assert stride == 24 and version == 0 and (size - 16) % stride == 0, "memory map format"
            entries = []
            for base, length, memory_type, reserved in struct.iter_unpack("<QQII", data[offset + 16:end]):
                assert length > 0 and base + length <= 1 << 64 and reserved == 0, "memory entry shape"
                entries.append({"start": base, "end": base + length, "type": memory_type})
            maps.append(entries)
        offset = aligned_end
    else:
        raise AssertionError("missing terminator")
    assert len(modules) == len(maps) == 1, "required tag multiplicity"
    return {"total_bytes": total, "tags": tags, "module": modules[0], "memory_map": maps[0]}


def reconcile(decoded, address, segments, probe_bytes):
    """Check framing-derived ranges against independent ELF load and ISO material."""
    module = decoded["module"]
    assert module["end"] - module["start"] == probe_bytes > 0, "module extent"
    info = [address, address + decoded["total_bytes"]]
    payload = [module["start"], module["end"]]
    kernel = [[row["physical"], row["physical"] + row["memory_bytes"]] for row in segments]
    regions = sorted([info, payload, *kernel])
    assert all(left[1] <= right[0] for left, right in zip(regions, regions[1:])), "load overlap"
    memory = sorted(decoded["memory_map"], key=lambda item: item["start"])
    assert all(left["end"] <= right["start"] for left, right in zip(memory, memory[1:])), "map overlap"
    usable = [(row["start"], row["end"]) for row in memory if row["type"] == 1]
    assert all(stop <= PROTOCOL["emulated_ram_bytes"] for _, stop in usable), "emulated RAM bound"
    assert all(sum(lower <= start < stop <= upper for lower, upper in usable) == 1
               for start, stop in regions), "not contained in usable RAM"
    return {"information": info, "module": payload, "kernel_load_segments": kernel, "usable": usable}


def controls(block, decoded, address, segments, probe_bytes):
    """Check offline altered records without altering emulator input or guest memory."""
    offset, = [row["offset"] for row in decoded["tags"] if row["type"] == 3]
    moved = bytearray(block)
    struct.pack_into("<II", moved, offset + 8, address, address + probe_bytes)
    wrong_end = bytearray(block)
    struct.pack_into("<I", wrong_end, offset + 12, decoded["module"]["end"] - 1)
    no_end = bytearray(block)
    struct.pack_into("<I", no_end, len(block) - 8, 0xff)
    refused = []
    for sample, reason in ((block[:-1], "information extent"), (no_end, "missing terminator"),
                           (wrong_end, "module extent"), (moved, "load overlap")):
        try:
            reconcile(decode(sample), address, segments, probe_bytes)
        except AssertionError as error:
            assert str(error) == reason, (reason, error)
            refused.append(reason)
        else:
            raise AssertionError(f"checker accepted altered {reason}")
    return refused


def observe(tools, args, root, iso, prior, commands):
    """Read at the entry breakpoint before executing any kernel instruction."""
    cfg, rc = root / "entry.cfg", root / "entry.rc"
    config = runpy.run_path(str(BOOT / "check.py"))["configuration"]
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    entry = prior["rip"]
    rc.write_text("\n".join([f"pbreak {entry:#x}", "c", "r", "creg", "sreg", *commands, "q", ""]))
    command = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    run = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(command), "/dev/null"],
                         cwd=root, env=env, input="", text=True, capture_output=True, timeout=85)
    assert run.returncode == 0 and not run.stderr, (run.returncode, run.stdout[-2500:], run.stderr)
    entry_stop = re.search(r"(?m)^\(0\) Breakpoint 1, (0x[0-9a-f]+) in ", run.stdout)
    assert entry_stop and int(entry_stop[1], 16) == entry, run.stdout[-2500:]
    trace = run.stdout[entry_stop.start():]
    patterns = {"rax": r"^rax: ([0-9a-f_]+)$", "rbx": r"^rbx: ([0-9a-f_]+)$", "rip": r"^rip: ([0-9a-f_]+)$",
                "cr0": r"^CR0=0x([0-9a-f]+)", "efer": r"^EFER=0x([0-9a-f]+)", "cs": r"^cs:0x([0-9a-f]+),"}
    observed = {key: int(re.search(pattern, trace, re.MULTILINE)[1].replace("_", ""), 16)
                for key, pattern in patterns.items()}
    assert observed == prior
    assert observed["rax"] == 0x36d76289 and observed["rbx"] and observed["rbx"] % 8 == 0
    assert observed["cr0"] & 1 and not observed["cr0"] & (1 << 31) and observed["efer"] == 0
    assert observed["cs"] & 3 == 0 and re.search(
        r"Code segment, base=0x00000000, limit=0xffffffff,.*32-bit$", trace, re.MULTILINE)
    return observed


def allocated(root):
    """Measure allocated workspace blocks without counting sparse zero extents."""
    return sum(item.stat().st_blocks * 512 for item in root.rglob("*") if item.is_file())


def stream_module(fifo, expected, extent, run_emulator):
    """Compare each byte from Bochs to independent ISO material without writing a RAM dump."""
    os.mkfifo(fifo)
    stop = Event()
    fd = os.open(fifo, os.O_RDWR | os.O_NONBLOCK)

    def compare():
        """Read bounded pipe buffers and maintain a streaming digest."""
        hasher = sha256()
        offset = 0
        deadline = monotonic() + 90
        with expected.open("rb") as source:
            while offset < extent:
                readable, _, _ = select.select([fd], [], [], 0.1)
                if not readable:
                    assert not stop.is_set() and monotonic() < deadline, ("module stream length", offset)
                    continue
                chunk = os.read(fd, min(65536, extent - offset))
                assert chunk and chunk == source.read(len(chunk)), ("independent module bytes", offset)
                hasher.update(chunk)
                offset += len(chunk)
            assert not source.read(1), "expected probe extent"
        return {"matched_bytes": offset, "sha256": hasher.hexdigest()}

    try:
        with ThreadPoolExecutor(max_workers=1) as pool:
            future = pool.submit(compare)
            try:
                run_emulator()
            finally:
                stop.set()
            return future.result()
    finally:
        os.close(fd)


def main():
    """Pin both artifacts and check their exact loader handoff without a dense image."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda item: Path(item).resolve(strict=True))
    args = parser.parse_args()
    for root, manifest in ((RT, "research_inputs_sha256"), (args.source, "source_sha256")):
        for name, value in PROTOCOL[manifest].items():
            assert digest((root / name).read_bytes()) == value, name
    load = json.loads((LOAD / "evidence.json").read_text())
    boot = json.loads((BOOT / "evidence.json").read_text())
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    all_artifacts = [*tools.values(), *(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")]
    hashes = {path.name: digest(path.read_bytes()) for path in all_artifacts}
    assert all(boot["tool_artifacts"][name] == value for name, value in hashes.items())
    grub = runpy.run_path(str(GRUB / "check.py"))
    sparse_media = runpy.run_path(str(XSAVE / "check.py"))["sparse_media"]
    profiles = {}
    for profile in PROTOCOL["profiles"]:
        previous = load["profiles"][profile]
        kernel = args.images / f"{profile}.elf"
        assert digest(kernel.read_bytes()) == previous["media"]["kernel_sha256"]
        with TemporaryDirectory(prefix="pc99-multiboot2-", dir=args.scratch) as directory:
            root = Path(directory)
            iso, media = sparse_media(grub, tools, args, root, kernel)
            assert media == previous["media"] == boot["results"][profile]["media"]
            footprints = [allocated(root)]
            register = previous["registers"]
            address = register["rbx"]
            capture = PROTOCOL["capture_bound_bytes"]
            info_command = f'writemem "info.bin" {address:#x} {capture:#x}'
            observed = observe(tools, args, root, iso, register, [info_command])
            block = (root / "info.bin").read_bytes()
            assert len(block) == capture
            decoded = decode(block)
            block = block[:decoded["total_bytes"]]
            checked = reconcile(decoded, address, previous["segments"], media["probe_bytes"])
            refused = controls(block, decoded, address, previous["segments"], media["probe_bytes"])
            footprints.append(allocated(root))
            start, stop = checked["module"]
            expected = root / "iso-tree" / "boot" / "probe.elf"
            fifo = root / "module.fifo"
            reads = [info_command, f'writemem "module.fifo" {start:#x} {stop - start:#x}']
            streamed = stream_module(fifo, expected, stop - start,
                                     lambda: observe(tools, args, root, iso, register, reads))
            assert streamed["sha256"] == media["probe_sha256"]
            assert (root / "info.bin").read_bytes()[:len(block)] == block, "repeated handoff block"
            footprints.append(allocated(root))
            assert max(footprints) <= PROTOCOL["allocated_scratch_bound_bytes"], footprints
            profiles[profile] = {"entry": observed, "media": media, "metadata": decoded, "range_check": checked,
                                 "boot_info_hex": block.hex(), "boot_info_sha256": digest(block),
                                 "module_ram": streamed, "offline_refusals": refused,
                                 "scratch_allocated_upper_checkpoint_bytes": max(footprints)}
    print(json.dumps({"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "python": platform.python_version(),
                      "source_sha256": PROTOCOL["source_sha256"], "research_inputs_sha256": PROTOCOL["research_inputs_sha256"],
                      "protocol_sha256": digest((HERE / "protocol.json").read_bytes()),
                      "checker_sha256": digest(Path(__file__).read_bytes()), "tools_sha256": hashes,
                      "profiles": profiles}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
