"""Independently check the pipe data, no-effect controls and release outcomes."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
OPS = ["probe", "read", "read", "read", "read", "read", "read", "close", "probe", "read", "close"]
READS = {1, 2, 3, 4, 5, 6, 9}
INVALID = {2, 8, 9, 10}


def expected(data, bad_fd):
    """Derive exact returned counts and bytes from the finite pipe input."""
    pieces = {1: b"", 3: data[:3], 4: data[3:], 5: b"", 6: b""}
    rows = []
    for j in range(len(OPS)):
        code = bad_fd if j in INVALID else 0
        count, raw = -1, -1
        if j in READS:
            value = pieces.get(j, b"")
            raw = int.from_bytes(value.ljust(3, b"\xa5"), "little")
            count = 0x7fff if code else len(value)
        rows.append([j + 1, code, count, raw])
    return rows


def audit_case(record, data, name):
    """Check guest results plus the distinct same-process release probe."""
    result = record["output"]
    wasi = name.startswith("wasm32")
    bad = 8 if wasi else 9
    rows = expected(data, bad)
    assert result["host_fifo_before"] and result["status"] == 0
    assert result["events"] == rows
    assert result["host_after"] == ("EBADF" if wasi else 9)
    desc = [0 if j != 2 else 0x7fffffff for j in range(len(rows))]
    if wasi:
        mapping = {"probe": "fd_fdstat_get", "read": "fd_read", "close": "fd_close"}
        assert result["calls"] == [[mapping[op], handle, event[1]] for op, handle, event in zip(OPS, desc, rows)]
    if name.endswith("-qemu"):
        calls = [["fcntl" if op == "probe" else op, handle,
                  -1 if event[1] else max(event[2], 0), event[1]]
                 for op, handle, event in zip(OPS, desc, rows)]
        assert record["guest_syscalls"] == [*calls, ["fcntl", 0, -1, 9]]
    else:
        assert not record["guest_syscalls"]
    return [{"operation": op, "status": "bad-fd" if row[1] else "ok", "value": row[2], "buffer": row[3]}
            for op, row in zip(OPS, rows)]


def refusals(case, data, name):
    """Reject incompatible effects and virtual-table-only closure in copied receipts."""
    checks = {
        "invalid-read-modified-buffer": ("output", "events", 2, 3),
        "short-read-changed-count": ("output", "events", 4, 2),
        "repeated-eof-lost": ("output", "events", 6, 2),
        "host-resource-not-released": ("output", "host_after"),
        "double-close-falsely-succeeded": ("output", "events", 10, 1),
    }
    results = []
    for label, path in checks.items():
        altered = deepcopy(case)
        component = altered
        for step in path[:-1]:
            component = component[step]
        component[path[-1]] = "altered" if path[-1] == "host_after" else component[path[-1]] ^ 1
        try:
            audit_case(altered, data, name)
        except AssertionError:
            results.append(label)
        else:
            raise AssertionError(f"accepted {label}")
    return results


def audit(record):
    """Compare distinct executed profiles and derive compact evidence."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert set(record["profiles"]) == set(PROTOCOL["profiles"])
    results = {}
    for name, profile in record["profiles"].items():
        traces = {case: audit_case(profile["cases"][case], bytes.fromhex(payload), name)
                  for case, payload in PROTOCOL["cases"].items()}
        numbers = profile["cases"]["five-byte"]["output"]
        control = profile["absent_import"]
        if name.startswith("wasm32"):
            assert control["output"] == {"error": "LinkError", "calls": [], "host_fifo_before": True, "host_after": 0}
        else:
            assert control is None
        rejected = refusals(profile["cases"]["five-byte"], bytes.fromhex(PROTOCOL["cases"]["five-byte"]), name)
        results[name] = {"artifact": profile["artifact"], "runtime": profile["runtime"], "traces": traces,
                         "host_after": numbers["host_after"], "offline_refusals": rejected,
                         "absent_required_import": control["output"]["error"] if control else None}
    reference = results["linux-x86_64-gcc"]["traces"]
    assert all(row["traces"] == reference for row in results.values())
    return {"profiles": results, "distinct_executed_profiles": len(results),
            "cases_per_profile": len(PROTOCOL["cases"]), "normalized_traces_equal": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    raw = json.loads(args.raw.read_bytes())
    summary = audit(raw)
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert summary == audit(other) and raw == other
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
