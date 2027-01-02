"""Check an exact two-segment higher-half ELF layout without executing the image."""

import argparse
from dataclasses import asdict, dataclass
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PIN = "924ee9c39be6e6f00bbdfdac78bda1f93e20a1b6"
HEADER = struct.Struct("<16sHHIQQQIHHHHHH")
PROGRAM = struct.Struct("<IIQQQQQQ")
PAGE = 4096
UPPER = 2 ** 64
HIGH_HALF = UPPER - 2 ** 47


@dataclass(frozen=True)
class Segment:
    flags: int
    offset: int
    virtual: int
    physical: int
    file_size: int
    memory_size: int
    alignment: int


class Refusal(ValueError):
    """A closed-profile ELF admission error."""


def require(condition, reason):
    """Report a stable refusal at the exact profile boundary."""
    if not condition:
        raise Refusal(reason)


def decode(raw):
    """Decode and validate the two exact file-backed and zero-fill ranges."""
    require(len(raw) >= HEADER.size, "short-header")
    ident, kind, machine, version, entry, phoff, _, flags, ehsize, entsize, count, *_ = HEADER.unpack_from(raw)
    require(ident == b"\x7fELF\x02\x01\x01" + bytes(9) and (kind, machine, version, flags) == (2, 62, 1, 0),
            "elf-profile")
    require((ehsize, phoff, entsize, count) == (64, 64, 56, 2), "program-table-profile")
    require(len(raw) >= phoff + count * entsize, "short-program-table")
    segments = []
    for i, wanted in enumerate((5, 6)):
        tag, *fields = PROGRAM.unpack_from(raw, phoff + i * entsize)
        seg = Segment(*fields)
        require(tag == 1, "nonload-segment")
        require(seg.flags == wanted, "segment-permissions")
        require(seg.alignment == PAGE and all(address % PAGE == 0 for address in
                                              (seg.offset, seg.virtual, seg.physical)), "segment-alignment")
        require(0 < seg.file_size <= seg.memory_size and seg.offset >= PAGE
                and seg.offset + seg.file_size <= len(raw), "file-extent")
        require(HIGH_HALF <= seg.virtual and seg.virtual + seg.memory_size <= UPPER, "virtual-window")
        require(0x100000 <= seg.physical and seg.physical + seg.memory_size <= 0x200000, "physical-window")
        segments.append(seg)
    code, data = segments
    require(code.file_size == code.memory_size and code.virtual <= entry < code.virtual + code.file_size,
            "entry-placement")
    require(code.virtual + code.memory_size <= data.virtual, "virtual-overlap")
    require(code.physical + code.memory_size <= data.physical, "physical-overlap")
    require(code.offset + code.file_size <= data.offset, "file-overlap")
    require(code.virtual - code.physical == data.virtual - data.physical, "load-delta")
    return entry, segments


def changed(raw, offset, kind, value):
    """Alter one isolated field of the toy ELF for a defensive parser control."""
    data = bytearray(raw)
    struct.pack_into(kind, data, offset, value)
    return bytes(data)


def controls(raw, segments):
    """Verify strict refusals without invoking a loader or executing the modified bytes."""
    code, data = segments
    first, second = HEADER.size, HEADER.size + PROGRAM.size
    malformed = {
        "short-header": raw[:10],
        "elf-profile": changed(raw, 18, "<H", 183),
        "program-table-profile": changed(raw, 56, "<H", 1),
        "short-program-table": raw[:160],
        "nonload-segment": changed(raw, second, "<I", 2),
        "segment-permissions": changed(raw, first + 4, "<I", 7),
        "segment-alignment": changed(raw, second + 16, "<Q", data.virtual + 1),
        "file-extent": changed(raw, second + 32, "<Q", data.memory_size + 1),
        "virtual-window": changed(raw, first + 16, "<Q", 0x800000000000),
        "physical-window": changed(raw, second + 24, "<Q", 0x200000),
        "entry-placement": changed(raw, 24, "<Q", data.virtual),
        "virtual-overlap": changed(raw, second + 16, "<Q", code.virtual),
        "physical-overlap": changed(raw, second + 24, "<Q", code.physical),
        "file-overlap": changed(raw, second + 8, "<Q", code.offset),
        "load-delta": changed(raw, second + 24, "<Q", data.physical + PAGE),
    }
    results = {}
    for expected, payload in malformed.items():
        try:
            decode(payload)
        except Refusal as observed:
            assert str(observed) == expected, (expected, observed)
        else:
            raise AssertionError(expected)
        results[expected] = sha256(payload).hexdigest()
    return results


def binutils_view(tool, directory, entry, segments):
    """Read the independent GNU ELF view and check exact layout and required closure."""
    view = subprocess.check_output([tool, "-W", "-h", "-l", "-S", "-r", "-s", "image.elf"], cwd=directory,
                                   env=environ | {"LC_ALL": "C"}, text=True, timeout=15)
    assert "There are no relocations in this file." in view
    assert not re.search(r"^\s*\[\s*\d+\]\s+\S+\s+(?:REL|RELA|DYNAMIC)\s", view, re.MULTILINE)
    assert not re.search(r"^\s*\[\s*\d+\]\s+\.interp\s", view, re.MULTILINE)
    assert "Entry point address:               " + hex(entry) in view
    rows = re.findall(r"^  LOAD\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+(0x\w+)\s+([RWE ]+)\s+(0x\w+)$",
                      view, re.MULTILINE)
    for row, seg in zip(rows, segments, strict=True):
        offset, virtual, physical, file_size, memory_size, flags, alignment = row
        assert [int(x, 16) for x in (offset, virtual, physical, file_size, memory_size, alignment)] == [
            seg.offset, seg.virtual, seg.physical, seg.file_size, seg.memory_size, seg.alignment]
        assert flags.replace(" ", "") == ("RE" if seg.flags == 5 else "RW")
    assert all(" UND " not in row for row in view.splitlines() if re.search(r"^\s+[1-9]\d*:", row))
    assert re.search(rf"^\s+\d+:\s+{entry:016x}\s+6\s+FUNC\s+GLOBAL\s+DEFAULT\s+\d+\s+_start$",
                     view, re.MULTILINE)
    assert re.search(r"^\s+00\s+\.text \.rodata\s*$", view, re.MULTILINE)
    assert re.search(r"^\s+01\s+\.data \.bss\s*$", view, re.MULTILINE)
    return view


def lean_probe(lean, directory, image_size, entry, segments):
    """Check range, zero-fill, disjointness and entry facts on the exact decoded segment pair."""
    source = '''import Layout
open X64Image
'''
    for name, segment in zip(("code", "data"), segments, strict=True):
        source += (f"def {name} : Segment := ⟨{segment.offset}, {segment.virtual}, {segment.physical}, "
                   f"{segment.file_size}, {segment.memory_size}⟩\n"
                   f"theorem {name}_profile : inProfile {image_size} {name} := by unfold inProfile; decide\n")
    source += f'''theorem file_entry : material code {entry} = some (some code.offset) := by decide
theorem virtual_disjoint : code.virtualBase + code.memorySize ≤ data.virtualBase := by decide
theorem physical_disjoint : code.physicalBase + code.memorySize ≤ data.physicalBase := by decide
theorem data_zero (address : Nat)
    (h : data.virtualBase + data.fileSize ≤ address ∧ address < data.virtualBase + data.memorySize) :
    material data address = some none := tail_is_zero data address h
#print axioms code_profile
#print axioms data_profile
#print axioms file_entry
#print axioms virtual_disjoint
#print axioms physical_disjoint
#print axioms data_zero
'''
    (directory / "Layout.lean").write_bytes((HERE / "Layout.lean").read_bytes())
    (directory / "Image.lean").write_text(source)
    common = [lean, "-DwarningAsError=true"]
    env = environ | {"LEAN_PATH": str(directory)}
    model_result = subprocess.run([*common, "-o", "Layout.olean", "Layout.lean"], cwd=directory, env=env,
                                  capture_output=True, text=True, check=True, timeout=45)
    exact_result = subprocess.run([*common, "Image.lean"], cwd=directory, env=env, capture_output=True,
                                  text=True, check=True, timeout=45)
    assert not model_result.stderr and not exact_result.stderr
    axioms = (model_result.stdout + exact_result.stdout).splitlines()
    assert len(axioms) == 9
    for report in axioms:
        if "[" in report:
            assert set(report.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert report.endswith("does not depend on any axioms"), report
    return {"theory": source, "axioms": axioms}


def main():
    """Build the freestanding fixture, check both ELF views and reproduce the Lean facts."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("assembler", "linker", "readelf", "lean"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    env = environ | {"LC_ALL": "C"}
    tools = {}
    for label, binary in vars(args).items():
        tools[label] = {"version": subprocess.check_output([binary, "--version"], env=env, text=True).splitlines()[0],
                        "sha256": sha256(binary.read_bytes()).hexdigest()}
    with TemporaryDirectory(prefix="llmlang-x64-closure-") as build:
        directory = Path(build)
        sources = ("entry.S", "Image.ld", "Layout.lean")
        for name in sources[:2]:
            (directory / name).write_bytes((HERE / name).read_bytes())
        assembler = ["--64", "-o", "entry.o", "entry.S"]
        linker = ["-nostdlib", "-static", "--build-id=none", "--orphan-handling=error", "-z", "max-page-size=4096",
                  "-T", "Image.ld", "-o", "image.elf", "entry.o"]
        subprocess.run([args.assembler, *assembler], cwd=directory, env=env, check=True, timeout=15)
        subprocess.run([args.linker, *linker], cwd=directory, env=env, check=True, timeout=15)
        raw = (directory / "image.elf").read_bytes()
        entry, segments = decode(raw)
        reference = binutils_view(args.readelf, directory, entry, segments)
        rejected = controls(raw, segments)
        theorem = lean_probe(args.lean, directory, len(raw), entry, segments)
        material = [raw[seg.offset:seg.offset + seg.file_size].hex() for seg in segments]
        assert material == ["b829000000c301030507", "1300000000000000"]
    print(json.dumps({"base_revision": PIN, "python": platform.python_version(), "tools": tools,
                      "source_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest() for name in sources},
                      "commands": {"assembler": assembler, "linker": linker}, "size_bytes": len(raw),
                      "elf_sha256": sha256(raw).hexdigest(), "entry": entry, "readelf_view": reference,
                      "segments": [asdict(segment) for segment in segments], "file_material_hex": material,
                      "refused_mutation_sha256": rejected, "lean": theorem}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
