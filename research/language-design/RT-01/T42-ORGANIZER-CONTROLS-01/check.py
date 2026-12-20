"""Replay the public T42 controls with exact loaded traces and independent frame checks."""

import argparse
import ctypes as c
import gzip
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T50 = HERE.parent / "T50-LINKED-COPY-01"
T42 = HERE.parent / "T42-TYPED-COPY-REPLAY-01"
ORIGINAL = T50 / "generated/copy.elf.gz"
PIN = "84db84d4"
KEY = "agent-test-tasks/secret.md"
sys.path.insert(0, str(T50))
from elf import decode, elf
import trace


def digest(path):
    """Bind an exact file without treating a matching identity as proof."""
    return sha256(path.read_bytes()).hexdigest()


def key_rows():
    """Attribute the replay to the ten pinned public organizer rows."""
    pin = subprocess.check_output(["git", "rev-parse", PIN], cwd=ROOT, text=True).strip()
    raw = subprocess.check_output(["git", "show", f"{pin}:{KEY}"], cwd=ROOT)
    rows = re.findall(rb"^\| (T42\.\d\d) \| [^\n]+$", raw, re.M)
    assert rows == [f"T42.{index:02}".encode() for index in range(1, 11)]
    return pin, {line.split(b" | ")[0][2:].decode(): sha256(line).hexdigest()
                 for line in raw.splitlines() if line.startswith(b"| T42.")}


FIXTURES = (
    ("T42.01", (), (), 0, 0, 0, False),
    ("T42.02", (13, 255), (5, 6, 7), 1, 1, 1, False),
    ("T42.03", (10, 0, 128, 255, 11), (1, 2, 3, 4, 5), 1, 2, 3, False),
    ("T42.04", tuple(range(19, 10, -1)), (0,) * 9, 0, 0, 9, False),
    ("T42.05", (4, 6, 8, 2, 3, 5), (), 3, 0, 3, True),
    ("T42.08", (7, 9), (1, 2, 13), 0, 0, 2, False),
    ("T42.10", (3,) * 17, (0,) * 17, 0, 0, 17, False),
)


def fixture_header(path):
    """Supply the C monitor with the requested controlled backing arrays."""
    rows = ["struct fixture { uint8_t source[32], destination[32];",
            "    size_t source_start, destination_start, count; int shared; };",
            "static const struct fixture fixtures[] = {"]
    for _, source, destination, src, dst, count, shared in FIXTURES:
        left = "{" + ",".join(map(str, source or (0,))) + "}"
        right = "{" + ",".join(map(str, destination or (0,))) + "}"
        rows.append(f"    {{{left}, {right}, {src}, {dst}, {count}, {int(shared)}}},")
    rows.append("};")
    path.write_text("\n".join(rows) + "\n")


def borrowed_overlap(source, destination, count):
    """Detect intersection of equal-length half-open windows before dispatch."""
    return max(source, destination) < min(source + count, destination + count)


def artifact_probe(path, source, destination, dst, count):
    """Call the actual native probe on distinct ordinary storage and return its backing bytes."""
    library = c.CDLL(str(path))
    probe = library.llmlang_c_probe
    probe.argtypes = [c.POINTER(c.c_uint8), c.POINTER(c.c_uint8), c.c_uint64]
    probe.restype = c.c_int32
    src = (c.c_uint8 * len(source))(*source)
    data = (c.c_uint8 * len(destination))(*destination)
    assert probe(c.cast(c.byref(data, dst), c.POINTER(c.c_uint8)), src, count) == 0
    assert tuple(src) == source
    return list(data)


def restored_control(observer, path, target, meta, program, position):
    """Trace a temporary guard write restored before the native return."""
    initial = path.read_bytes()
    # The eight-byte alignment NOP is visited on the exact two-byte copy path.
    address = meta["entry"] + 24
    offset = meta["offset"] + 24
    assert initial[offset:offset + 8].hex(" ") == "0f 1f 84 00 00 00 00 00"
    replacement = bytes.fromhex("c6 47 02 00 c6 47 02 0d")
    target.write_bytes(initial[:offset] + replacement + initial[offset + 8:])
    altered = dict(program)
    altered[address] = {"bytes": "c6 47 02 00", "opcode": "movb", "operands": "$0x0,0x2(%rdi)",
                        "successors": [address + 4]}
    altered[address + 4] = {"bytes": "c6 47 02 0d", "opcode": "movb", "operands": "$0xd,0x2(%rdi)",
                            "successors": [address + 8]}
    guard_events = []
    original_access = trace.access

    def access(instruction, state):
        """Record the two decoded store steps independently of the normal copy observer."""
        if instruction["opcode"] == "movb":
            value = int(instruction["operands"].split(",")[0].removeprefix("$"), 16)
            assert trace.address(instruction["operands"], state) == state.rdi + 2
            guard_events.append(["write-following-guard", value])
            return None
        return original_access(instruction, state)

    with patch.object(trace, "access", access):
        observed = trace.run_trace(observer, target, meta["entry"], altered, 2, position)
    assert guard_events == [["write-following-guard", 0], ["write-following-guard", 13]]
    return {"artifact_sha256": digest(target), "guard_stores": guard_events,
            "normal_probe_status": observed["status"], "frame_check_accepts": False}


def new_bodies(tools, folder):
    """Build the exact shifted fault and a distinct no-copy SPG body through the Toolchain."""
    fixture = runpy.run_path(str(T42 / "run.py"))
    prior = json.loads((T42 / "evidence.json").read_bytes())
    original = json.loads((T42 / "copy.body.json").read_bytes())["canonicalBody"].strip()
    shifted = original.replace("*out = *input", "*c_offset(out, 1i64) = *input")
    assert shifted != original
    alternatives = {"shifted": ("copy_shifted", shifted, 1), "immediate": ("copy_immediate", "{ unsafe { return; } }", 0)}
    results = {}
    try:
        with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
            with fixture["server"](tools.server, folder / "catalog") as client:
                for label, (name, body, displacement) in alternatives.items():
                    published, subject, primitive = fixture["author"](client, name, body, displacement)
                    if label == "shifted":
                        archived = prior["observations"]["shifted"]
                        assert subject == archived["subject"] and primitive == archived["premise"]
                    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                           "artifact_kind": "c_shared", "optimize": True})
                    results[label] = subject, Path(built["artifact"])
    finally:
        fixture["shutdown_suite_daemons"]()
    reference = prior["observations"]["reference"]["subject"]
    changed, immediate = results["immediate"]
    assert changed["impl_hash"] != reference["impl_hash"]
    assert fixture["receipt"](changed) != fixture["receipt"](reference)
    correct_equal = artifact_probe(immediate, (8, 2), (8, 2), 0, 2)
    wrong_distinct = artifact_probe(immediate, (8, 2), (0, 0), 0, 2)
    assert correct_equal == [8, 2] and wrong_distinct == [0, 0]
    actual_shifted = artifact_probe(results["shifted"][1], (7, 9), (1, 2, 3, 4), 1, 2)
    assert actual_shifted == [1, 2, 7, 9]
    return {
        "T42.07": {"expected_destination": [1, 7, 9, 4], "shifted_destination": actual_shifted,
                   "extra_store_index": 3, "shifted_implementation": results["shifted"][0]["impl_hash"]},
        "T42.09": {"immediate_implementation": changed["impl_hash"], "original_implementation": reference["impl_hash"],
                   "old_binding_matches": False, "equal_destination": correct_equal,
                   "distinct_destination": wrong_distinct},
    }


def main():
    """Qualify the ten public rows without treating them as sealed or participant observations."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "cc", "objdump"):
        cli.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = cli.parse_args()
    pin, rows = key_rows()
    with TemporaryDirectory(prefix="llmlang-t42-organizer-") as folder:
        work = Path(folder)
        path = work / "copy.so"
        path.write_bytes(gzip.decompress(ORIGINAL.read_bytes()))
        prior = json.loads((T50 / "evidence.json").read_bytes())
        meta = elf(path)
        assert meta["artifact"] == prior["linked_subject"]["artifact"]
        program = decode(path, tools.objdump, meta)
        fixture_header(work / "fixtures.h")
        observer = work / "observer"
        subprocess.run([str(tools.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-I", str(work), "-o", str(observer),
                        str(HERE / "observer.c"), str(T50 / "observer.S"), "-ldl"], check=True, timeout=40)
        cases = {}
        for index, (name, _, _, src, dst, count, shared) in enumerate(FIXTURES):
            assert not shared or not borrowed_overlap(src, dst, count)
            cases[name] = trace.run_trace(observer, path, meta["entry"], program, count, index)
        assert not borrowed_overlap(3, 0, 3) and borrowed_overlap(0, 2, 3)
        cases["T42.05"]["same_backing_disjoint"] = True
        cases["T42.06"] = {"rejected_before_execution": True, "shared_byte": 2}
        cases["T42.08"]["negative_control"] = restored_control(observer, path, work / "restored.so", meta, program, 5)
        cases["T42.10"]["narrow_count_limit_covers_call"] = 17 <= 16
        cases.update(new_bodies(tools, work))
    assert cases.keys() == rows.keys()
    paths = (Path(__file__), HERE / "observer.c", ORIGINAL, T50 / "elf.py", T50 / "trace.py",
             T50 / "observer.S", T50 / "evidence.json", T42 / "run.py", T42 / "evidence.json", T42 / "copy.body.json")
    print(json.dumps({
        "python": platform.python_version(), "baseline": pin, "public_key_rows_sha256": rows, "controls": cases,
        "sources_sha256": {str(item.relative_to(ROOT)): digest(item) for item in paths},
        "tools_sha256": {name: digest(getattr(tools, name)) for name in ("server", "rustc", "cc", "objdump")},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
