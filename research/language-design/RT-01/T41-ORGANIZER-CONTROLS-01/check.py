"""Replay public organizer controls for T41 against its exact compiled reference."""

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
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TRACE = HERE.parent / "T41-NATIVE-READ-ORDER-01"
SOURCE = HERE.parent / "T41-CHECKED-ARRAY-SUM-01"
T50 = HERE.parent / "T50-LINKED-COPY-01"
PIN = "7d1f4d9aef309ad024b6d259a812656f58fc8392"
KEY = "agent-test-tasks/secret.md"
HIGH, LOW = (1 << 63) - 1, -(1 << 63)


def hash_bytes(raw):
    """Bind exact bytes without assigning a claim scope to the hash itself."""
    return sha256(raw).hexdigest()


def key_rows():
    """Pin all ten existing control rows without embedding organizer text in the result receipt."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:{KEY}"], cwd=ROOT)
    matches = re.findall(rb"^\| (T41\.\d\d) \| [^\n]+$", raw, re.M)
    assert matches == [f"T41.{i:02}".encode() for i in range(1, 11)]
    return {line.split(b" | ")[0][2:].decode(): hash_bytes(line)
            for line in raw.splitlines() if line.startswith(b"| T41.")}


def prefix(values):
    """Independently derive the signed result and read prefix in unbounded arithmetic."""
    for cursor in range(len(values)):
        total = sum(values[:cursor + 1])
        if total < LOW or total > HIGH:
            return ("Overflow", cursor), list(range(cursor + 1))
    return ("Sum", sum(values)), list(range(len(values)))


def run_reference(trace, observer, path, entries, values):
    """Check all three projections and compare their complete load-index sequences."""
    (tag, payload), reads = prefix(values)
    expected = {"tag": int(tag == "Overflow"), "index": payload if tag == "Overflow" else 0,
                "total": payload if tag == "Sum" else 0}
    result = {}
    for field, (code, entry, listing) in entries.items():
        value, visited, pcs = trace["execute"](observer, path, f"llmlang_c_{field}", code,
                                                entry, listing, values, reads)
        mask = (1 << (32 if field == "tag" else 64)) - 1
        assert value & mask == expected[field] & mask and visited == reads
        result[field] = {"return": expected[field], "read_indices": visited, "steps": len(pcs)}
    return result


def prefetch_control(path, destination, trace, observer, entry_record):
    """Insert a defined extra read of the third fixture element into the index projection."""
    code, entry, original = entry_record
    position = entry + 25
    assert bytes.fromhex(original[position]["bytes"]) == bytes.fromhex("0f 1f 80 00 00 00 00")
    raw = path.read_bytes()
    assert raw.count(code) == 1
    offset = raw.index(code) + 25
    injected = bytes.fromhex("4c 8b 5f 10 0f 1f 00")
    controls = dict(original)
    controls[position] = {"bytes": "4c 8b 5f 10", "opcode": "mov", "operands": "0x10(%rdi),%r11"}
    controls[position + 4] = {"bytes": "0f 1f 00", "opcode": "nopl", "operands": "(%rax)"}
    changed = raw[:offset] + injected + raw[offset + len(injected):]
    destination.write_bytes(changed)
    values = (HIGH, 1, 9)
    modified = code[:25] + injected + code[25 + len(injected):]
    index, reads, _ = trace["execute"](observer, destination, "llmlang_c_index", modified,
                                      entry, controls, values, [0, 2, 1])
    tag, permitted = prefix(values)
    assert index == tag[1] and reads != permitted
    return {"artifact_sha256": hash_bytes(changed), "return": tag, "observed_reads": reads,
            "required_reads": permitted, "trace_accepted": False}


def wrapping_control(toolchain, tools, directory, ref):
    """Replay the exact wrapping fault and compare its SPG binding with the checked subject."""
    source = json.loads((SOURCE / "sum.body.json").read_bytes())["canonicalBody"].strip()
    control = toolchain["wrapping_body"](source).replace("@PACKAGE@", "t41_wrapping")
    expected = json.loads((SOURCE / "evidence.json").read_bytes())
    try:
        with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
            with toolchain["server"](tools.server, directory) as client:
                published, bound = toolchain["author"](client, "wrapping", control)
                assert bound == expected["variants"]["wrapping"]["subject"]
                built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                      "artifact_kind": "c_shared", "optimize": True})
                fields = toolchain["load"](Path(built["artifact"]))
                actual = toolchain["native"](fields, (c.c_int64 * 2)(HIGH, 1), 2)
    finally:
        toolchain["shutdown_suite_daemons"]()
    assert actual == ("Sum", LOW) and bound["implementation"] != ref
    wanted, _ = prefix((HIGH, 1))
    return {"reference_implementation": ref, "wrapping_implementation": bound["implementation"],
            "previous_binding_matches": False, "wrapping": actual, "reference": wanted}


def main():
    """Replay the characterized controls with actual source, ELF and runtime evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "objdump", "cc"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    trace = runpy.run_path(str(TRACE / "check.py"))
    t41 = runpy.run_path(str(SOURCE / "run.py"))
    reference = json.loads((TRACE / "evidence.json").read_bytes())["subject"]
    rows = key_rows()
    cases = (
        ((), ("Sum", 0)),
        ((LOW, HIGH, 1, HIGH), ("Sum", HIGH)),
        ((HIGH, -1, 2, -2), ("Overflow", 2)),
        ((LOW, 1, -2, 2), ("Overflow", 2)),
        ((LOW, HIGH, HIGH, 1, 0), ("Sum", HIGH)),
        ((0, -1, HIGH, 2, LOW), ("Overflow", 3)),
        ((4, -7, 8), ("Sum", 5)),
    )
    original = TRACE / "generated/ordered_sum-37.elf.gz"
    with TemporaryDirectory(prefix="llmlang-t41-organizer-") as folder:
        work = Path(folder)
        linked = work / "reference.so"
        linked.write_bytes(gzip.decompress(original.read_bytes()))
        observer = work / "observer"
        subprocess.run([str(tools.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-o", str(observer),
                        str(HERE / "observer.c"), str(T50 / "observer.S"), "-ldl"], check=True, timeout=40)
        entries = {field: trace["load_entry"](linked, tools.objdump, f"llmlang_c_{field}")
                   for field in ("tag", "index", "total")}
        cases_report = {}
        for index, (values, expected) in enumerate(cases, 1):
            outcome, reads = prefix(values)
            assert outcome == expected
            key = f"T41.{index:02}"
            observed = run_reference(trace, observer, linked, entries, values)
            cases_report[key] = {"outcome": outcome, "reads": reads, "projections": observed}
        cases_report["T41.07"]["backing_read_positions"] = [1 + i for i in cases_report["T41.07"]["reads"]]
        cases_report["T41.08"] = prefetch_control(linked, work / "extra-read.so", trace, observer, entries["index"])
        witness = (LOW, -1)
        assert all(LOW <= value <= HIGH for value in witness)
        assert prefix(witness)[0] == ("Overflow", 1)
        cases_report["T41.09"] = {"all_prefixes_fit": False, "admitted_i64_view": True,
                                 "projections": run_reference(trace, observer, linked, entries, witness)}
        cases_report["T41.10"] = wrapping_control(t41, tools, work / "catalog", reference)
    assert cases_report.keys() == rows.keys()
    assert sum((0, -1, HIGH, 2, LOW)) == 0 and HIGH + HIGH > HIGH
    files = (HERE / "observer.c", Path(__file__), TRACE / "check.py", TRACE / "evidence.json",
             SOURCE / "run.py", SOURCE / "sum.body.json", SOURCE / "evidence.json", T50 / "observer.S", original)
    print(json.dumps({
        "python": platform.python_version(), "baseline": PIN, "public_key_rows_sha256": rows,
        "controls": cases_report, "sources_sha256": {str(path.relative_to(ROOT)): hash_bytes(path.read_bytes())
                                                      for path in files},
        "tools_sha256": {name: hash_bytes(getattr(tools, name).read_bytes())
                         for name in ("server", "rustc", "cc", "objdump")},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
