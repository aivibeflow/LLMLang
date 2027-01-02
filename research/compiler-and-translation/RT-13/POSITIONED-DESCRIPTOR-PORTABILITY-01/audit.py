"""Reconstruct bytes, file positions and refusal effects independently of both providers."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
OPS = ("unused", "open", "seek", "pread", "pwrite", "tell", "read", "write", "close", "probe")
WASI_CALLS = ("unused", "path_open", "fd_seek", "fd_pread", "fd_pwrite",
              "fd_tell", "fd_read", "fd_write", "fd_close", "fd_fdstat_get")


def vocabulary(error, op, wasm):
    """Translate only the exact contextual rejection statuses admitted by the protocol."""
    if not error:
        return "ok"
    if op == "probe" and error == (8 if wasm else 9):
        return "closed"
    if op in ("pwrite", "write") and error == (76 if wasm else 9):
        return "write-denied"
    raise AssertionError((op, error, wasm))


def normalized(row, wasm):
    """Keep result, observable bytes, ordered operations and exact cursor results."""
    events = [[OPS[op], role, vocabulary(errno, OPS[op], wasm), val, payload]
              for op, role, errno, val, payload in row["events"]]
    if wasm:
        assert row["calls"] == [[WASI_CALLS[op], errno] for op, _, errno, _, _ in row["events"]]
    return {"status": row["status"], "file": row["file"], "events": events}


def packed(data):
    """Encode a logical byte sequence using the fixture's explicit little-endian ABI."""
    return int.from_bytes(data, "little")


def oracle(case, mutation=0):
    """Project independent byte-array and cursor operations across the two owned handles."""
    original = PLAN["initial_ascii"].encode("ascii")
    file = bytearray(original)
    off, n = (case[key] for key in ("offset", "count"))
    if not (0 <= n <= 3 and 0 <= off <= 7):
        return {"status": 4, "file": file.hex(), "events": []}
    writable = case["access"] == "write"
    a, b = PLAN["seed_positions"]
    events = [["open", 0, "ok", int(writable), 0], ["open", 1, "ok", 0, 0],
              ["seek", 0, "ok", a, a], ["seek", 1, "ok", b, b]]
    data = original[off:off + n]
    if mutation == 1:
        events.append(["seek", 0, "ok", off, off])
        events.append(["read", 0, "ok", len(data), packed(data)])
        a = off + len(data)
    else:
        events.append(["pread", 0, "ok", len(data), packed(data)])
    replacement = PLAN["replacement_ascii"].encode()[:n]
    operation = "pwrite"
    if mutation == 2:
        operation = "write"
        events.append(["seek", 0, "ok", off, off])
        a = off + n
    if writable and n:
        file.extend(bytes(max(0, off + n - len(file))))
        file[off:off + n] = replacement
    events.append([operation, 0, "ok" if writable else "write-denied", n if writable else -1, packed(replacement)])
    events.extend((["tell", 0, "ok", a, 0], ["tell", 1, "ok", b, 0]))
    for role, cursor in enumerate((a, b)):
        data = file[cursor:cursor + 1]
        events.append(["read", role, "ok", len(data), packed(data)])
    events.extend((["close", 1, "ok", 0, 0], ["close", 0, "ok", 0, 0],
                   ["probe", 0, "closed", 0, 0], ["probe", 1, "closed", 0, 0]))
    return {"status": 0 if writable else 2, "file": file.hex(), "events": events}


def syscall_oracle(row, mutation):
    """Compare independent QEMU operation order and error/result fields for actual descriptors."""
    syscalls = row["guest_syscalls"]
    observed = [[name, role, value, error] for name, role, value, error in syscalls]
    events = []
    for op, role, status, value, _ in oracle(PLAN["cases"][0], mutation)["events"]:
        emitted = {"seek": "lseek", "tell": "lseek", "probe": "fcntl"}.get(op, op)
        result = 0 if op == "open" else value
        error = 9 if status == "closed" else 0
        if error:
            result = -1
        events.append([emitted, role, result, error])
    assert observed == events, (observed, events)


def audit(record):
    """Check ordinary executions, real cursor controls and missing provider refusal."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    for path, details in record["source"].items():
        assert sha256((HERE / path).read_bytes()).hexdigest() == details["sha256"]
    expected_lanes = list(product(PLAN["targets"], PLAN["optimization"]))
    assert [(row["profile"], row["optimization"]) for row in record["lanes"]] == expected_lanes
    dispositions = {"ordinary_cases": 0, "cursor_controls_refused": 0, "missing_imports_refused": 0,
                    "guest_syscall_traces": 0}
    profiles = {}
    for lane in record["lanes"]:
        profile = lane["profile"]
        wasm = profile.startswith("wasm32")
        scopes = {"linux-x86_64-gcc": "host-native-x86_64", "wasm32-clang-node-wasi": "node-hosted-wasi-preview1"}
        assert lane["runtime"]["scope"] == scopes.get(profile, "qemu-linux-user-to-host-kernel")
        assert set(lane["cases"]) == {case["id"] for case in PLAN["cases"]}
        for case in PLAN["cases"]:
            name = case["id"]
            real = lane["cases"][name]
            assert normalized(real, wasm) == oracle(case), (profile, name, real)
            dispositions["ordinary_cases"] += 1
        first = lane["cases"]["replace-middle"]
        expected = oracle(PLAN["cases"][0])
        if "guest_syscalls" in first:
            syscall_oracle(first, 0)
            dispositions["guest_syscall_traces"] += 1
        for label, mutation in (("1", 1), ("2", 2)):
            raw = lane["mutations"][label]
            changed = normalized(raw, wasm)
            assert changed == oracle(PLAN["cases"][0], mutation)
            assert changed["status"] == expected["status"] and changed["file"] == expected["file"]
            before = next(row for row in expected["events"] if row[0] == "pread")
            after = next(row for row in changed["events"] if row[0] == ("read" if mutation == 1 else "pread"))
            assert before[1:] == after[1:]
            assert [item for item in expected["events"] if item[0] == "tell"] == [
                ["tell", 0, "ok", 2, 0], ["tell", 1, "ok", 4, 0]]
            assert [item for item in changed["events"] if item[0] == "tell"] == [
                ["tell", 0, "ok", 5, 0], ["tell", 1, "ok", 4, 0]]
            assert [item for item in changed["events"] if item[0] == "read"][-2:] == [
                ["read", 0, "ok", 1, ord("f")], ["read", 1, "ok", 1, ord("Y")]]
            if "guest_syscalls" in raw:
                syscall_oracle(raw, mutation)
                dispositions["guest_syscall_traces"] += 1
            dispositions["cursor_controls_refused"] += 1
        if wasm:
            assert lane["missing_import"] == {
                "error": "LinkError", "calls": [], "file": PLAN["initial_ascii"].encode().hex()}
            dispositions["missing_imports_refused"] += 1
        else:
            assert lane["missing_import"] is None
        readonly = lane["cases"]["read-only"]
        err, = [row[2] for row in readonly["events"] if OPS[row[0]] == "pwrite"]
        probes = sorted({row[2] for row in readonly["events"] if OPS[row[0]] == "probe"})
        profiles[f"{profile}-O{lane['optimization']}"] = {
            "scope": lane["runtime"]["scope"], "artifact_sha256": lane["artifact"]["sha256"],
            "readonly_write_errno": err, "closed_descriptor_errno": probes}
    return {"checks": dispositions, "lanes": profiles,
            "normal_a_cursor": 2, "mutation_a_cursor": 5, "normal_b_cursor": 4,
            "short_count": 1, "eof_count": 0}


def main():
    """Audit the archived or newly reproduced raw files with exact replay comparison."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    p.add_argument("--compare", type=Path)
    args = p.parse_args()
    data = args.raw.read_bytes()
    result = audit(json.loads(data))
    if args.compare:
        assert data == args.compare.read_bytes()
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
