"""Compare all admitted kernel ELF load bytes to RAM at the GRUB handoff."""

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
PIN = "f7848a551848d90c0a0545075fd34c8a88347fbc"
GRUB = HERE.parent / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = HERE.parent / "SEL4-X64-BOCHS-BOOT-01"
BUILD = HERE.parent / "SEL4-X64-BUILD-SCOPE-01"


def sha(data):
    """Identify exact bytes for the artifact and replay dependencies."""
    return sha256(data).hexdigest()


def exact(path):
    """Refuse locally changed inputs relative to the published checkpoint."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def layout(elf, native_header_view, prior_header_view):
    """Read the admitted ELF64 load table and compare the independent build view."""
    assert native_header_view == prior_header_view
    assert elf[:7] == b"\x7fELF\x02\x01\x01"
    elf_type, machine = struct.unpack_from("<HH", elf, 16)
    entry, table = struct.unpack_from("<QQ", elf, 24)
    stride, count = struct.unpack_from("<HH", elf, 54)
    assert (elf_type, machine, stride, count) == (2, 62, 56, 3)
    rows = []
    past_physical = 0
    for index in range(count):
        kind, perms, pos, virt, phys, file_bytes, mem_bytes, align = struct.unpack_from(
            "<II6Q", elf, table + index * stride)
        assert kind == 1 and perms == 7 and pos + file_bytes <= len(elf)
        assert 0 < file_bytes < mem_bytes and past_physical <= phys
        past_physical = phys + mem_bytes
        rows.append({"offset": pos, "virtual": virt, "physical": phys, "file_bytes": file_bytes,
                     "memory_bytes": mem_bytes, "alignment": align, "flags": perms})
    native_rows = re.findall(r"(?m)^  LOAD\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+RWE\s+(0x\w+)$",
                             native_header_view)
    keys = ("offset", "virtual", "physical", "file_bytes", "memory_bytes", "alignment")
    assert [[row[key] for key in keys] for row in rows] == [[int(word, 16) for word in row] for row in native_rows]
    assert rows[0]["physical"] == rows[0]["virtual"] <= entry < rows[0]["physical"] + rows[0]["file_bytes"]
    return entry, rows


def reconcile(row, elf, observed):
    """Check the complete file-backed prefix and complete zero-filled tail."""
    pos, size = row["offset"], row["file_bytes"]
    assert len(observed) == row["memory_bytes"], "segment size"
    assert observed[:size] == elf[pos:pos + size], "file-backed bytes"
    assert not any(observed[size:]), "zero-fill bytes"


def compare(row, elf, observed):
    """Check actual bytes and exercise one negative discriminator for each claim."""
    reconcile(row, elf, observed)
    altered = bytearray(observed)
    controls = {}
    for position, reason in ((0, "file-backed bytes"), (row["file_bytes"], "zero-fill bytes")):
        altered[position] ^= 1
        try:
            reconcile(row, elf, altered)
        except AssertionError as error:
            assert str(error) == reason
            controls[reason] = "refused"
        else:
            raise AssertionError(f"Mutation accepted: {reason}")
        altered[position] ^= 1
    return row | {"ram_sha256": sha(observed), "file_prefix_sha256": sha(observed[:row["file_bytes"]]),
                  "zero_tail_bytes": row["memory_bytes"] - row["file_bytes"], "negative_controls": controls}


def observe(args, root, iso, tools, config, entry, rows):
    """Stop before the first instruction and dump the complete linear load intervals."""
    cfg, rc = root / "loader.bochsrc", root / "loader.rc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    dumps = [(f"load-{i}.bin", row) for i, row in enumerate(rows)]
    reads = [f'writemem "{name}" {row["physical"]:#x} {row["memory_bytes"]:#x}' for name, row in dumps]
    rc.write_text("\n".join([f"pbreak {entry:#x}", "c", "r", "creg", "sreg",
                            f'xp /1wx {rows[0]["physical"]:#x}', *reads, "q", ""]))
    cmd = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    result = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(cmd), "/dev/null"], cwd=root, env=env,
                            input="", text=True, capture_output=True, timeout=85)
    assert result.returncode == 0 and not result.stderr, (result.returncode, result.stdout[-3500:], result.stderr)
    found = re.search(r"(?m)^\(0\) Breakpoint 1, (0x[0-9a-f]+) in ", result.stdout)
    assert found and int(found[1], 16) == entry
    trace = result.stdout[found.start():].strip()
    regs = {key.lower(): int(re.search(pattern, trace, re.MULTILINE)[1].replace("_", ""), 16)
            for key, pattern in {"rax": r"^rax: ([0-9a-f_]+)$", "rbx": r"^rbx: ([0-9a-f_]+)$",
                                 "rip": r"^rip: ([0-9a-f_]+)$", "CR0": r"^CR0=0x([0-9a-f]+)",
                                 "EFER": r"^EFER=0x([0-9a-f]+)", "cs": r"^cs:0x([0-9a-f]+),"}.items()}
    assert regs["rip"] == entry and regs["rax"] == 0x36D76289 and regs["rbx"] % 8 == 0 and regs["rbx"] != 0
    assert regs["cs"] & 3 == 0 and regs["cr0"] & 1 and not regs["cr0"] & (1 << 31) and regs["efer"] == 0
    assert re.search(r"Code segment, base=0x00000000, limit=0xffffffff,.*32-bit$", trace, re.MULTILINE)
    assert re.search(r"(?m)^0x0*100000 <bogus\+\s+0>:\s+0x464c457f$", trace)
    return regs, [(root / name).read_bytes() for name, _ in dumps], trace.splitlines()


def main():
    """Recreate pinned GRUB media and compare the entry RAM on both profiles."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda item: Path(item).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    paths = [GRUB / name for name in ("check.py", "early.cfg", "probe.ld", "probe.S")]
    paths += [BOCHS / name for name in ("check.py", "evidence.json")]
    paths += [BUILD / "evidence.json"]
    inputs = {str(path.relative_to(ROOT)): sha(exact(path)) for path in paths}
    grub, bochs = (runpy.run_path(str(directory / "check.py")) for directory in (GRUB, BOCHS))
    boot = json.loads(exact(BOCHS / "evidence.json"))
    build = json.loads(exact(BUILD / "evidence.json"))
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    hashes = {path.name: sha(path.read_bytes()) for path in tools.values()}
    assert all(boot["tool_artifacts"][name] == digest for name, digest in hashes.items())
    readelf = Path("/usr/bin/readelf")
    hashes["readelf"] = sha(readelf.read_bytes())
    profiles, raw = {}, {}
    for profile, previous in boot["results"].items():
        kernel = args.images / f"{profile}.elf"
        elf = kernel.read_bytes()
        assert sha(elf) == previous["media"]["kernel_sha256"] == build["profiles"][profile]["elf_sha256"]
        view = subprocess.check_output([readelf, "-W", "-l", kernel], text=True, env={"LC_ALL": "C"})
        entry, rows = layout(elf, view, build["profiles"][profile]["binutils_view"])
        with TemporaryDirectory(prefix="kernel-load-", dir=args.scratch) as work:
            root = Path(work)
            iso, media = grub["make_iso"](args.grub_tools, tools, root, kernel, True)
            assert media == previous["media"]
            regs, dumps, trace = observe(args, root, iso, tools, bochs["configuration"], entry, rows)
        profiles[profile] = {"media": media, "registers": regs,
                             "segments": [compare(row, elf, dump) for row, dump in zip(rows, dumps, strict=True)]}
        raw[profile] = trace
    args.raw.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"pin": PIN, "inputs": inputs, "tools": hashes, "profiles": profiles}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
