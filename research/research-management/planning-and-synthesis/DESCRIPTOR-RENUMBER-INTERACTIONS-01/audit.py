"""Independently check descriptor outcomes and finite projection refinements."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
OPS = {1: "probe", 2: "read", 3: "close", 4: "transfer"}
WASI_IMPORTS = {"probe": "fd_fdstat_get", "read": "fd_read",
                "close": "fd_close", "transfer": "fd_renumber"}
PROJECTIONS = tuple(PLAN["comparison_projections"])


def trace_shape(row, parameters):
    """Verify the event interface against the preregistered sequence."""
    source, target, vacant = parameters
    prefix = [("probe", 0, 0), ("probe", 1, 0)]
    if vacant:
        prefix.append(("close", 1, 0))
    prefix.extend([("read", 0, 0), ("transfer", source, target)])
    suffix = [("probe", 0, 0), ("probe", 1, 0), ("read", 0, 0), ("read", 1, 0),
              ("close", 0, 0), ("read", 1, 0), ("close", 1, 0), ("probe", 0, 0), ("probe", 1, 0)]
    assert [(OPS[e[0]], e[1], e[2]) for e in row["events"]] == prefix + suffix
    for op, _, _, error, size, octet in row["events"]:
        if OPS[op] == "read" and not error:
            assert size in (0, 1) and (octet == -1 if size == 0 else 0 <= octet <= 255)
        else:
            assert size == -1 and octet == -1


def normalize(row, wasi):
    """Normalize just the observed success and bad-descriptor codes."""
    meanings = {0: "ok", 8 if wasi else 9: "badfd"}
    return tuple((OPS[operation], slot, target, meanings[status], count, value)
                 for operation, slot, target, status, count, value in row["events"])


def derive(operations, source, target, move, allow_vacant):
    """Interpret logical slots and offsets; a duplicate names the same open description."""
    slots = {0: 0, 1: 1}
    position = [0, 0]
    contents = (source.encode("ascii"), target.encode("ascii"))
    reference = []
    for op, slot, destination, *_ in operations:
        handle = slots.get(slot)
        status, count, data = "ok", -1, -1
        if handle is None or (op == "transfer" and destination not in (0, 1)):
            status = "badfd"
        elif op == "transfer":
            if not allow_vacant and destination not in slots:
                status = "badfd"
            elif slot != destination:
                slots[destination] = handle
                if move:
                    del slots[slot]
        elif op == "close":
            del slots[slot]
        elif op == "read":
            tail = contents[handle][position[handle]:]
            count = min(1, len(tail))
            if count:
                data = tail[0]
                position[handle] += 1
        reference.append((op, slot, destination, status, count, data))
    assert not slots
    return tuple(reference), position


def verify_wasi(trace, row):
    """Join every guest event to the actual import, with host slot transitions."""
    for (op, slot, target, status, _, _), api in zip(trace, row["calls"], strict=True):
        assert api["name"] == WASI_IMPORTS[op] and api["fd"] == slot
        assert api["status"] == (8 if status == "badfd" else 0)
        assert api["target"] == (target if op == "transfer" else None)
        if op in ("read", "probe") or status == "badfd":
            assert api["before"] == api["after"], api
    entry, = [api for api in row["calls"] if api["name"] == "fd_renumber"]
    assert row["finalHost"] == ["EBADF", "EBADF"]
    if entry["status"] == 0 and entry["fd"] != entry["target"]:
        assert entry["before"] == ["source", "destination"] and entry["after"] == ["source", "EBADF"]
    return entry


def verify_qemu(raw, trace, move):
    """Connect reads and actual dup/close adjacency to QEMU guest syscall receipts."""
    read_results = [(slot, -1 if status == "badfd" else count, 9 if status == "badfd" else 0)
                    for op, slot, _, status, count, _ in trace if op == "read"]
    traced_reads = [(row[1], row[3], row[4]) for row in raw["syscalls"] if row[0] == "read"]
    assert read_results == traced_reads
    transfer, = [row for row in trace if row[0] == "transfer"]
    _, slot, target, status, _, _ = transfer
    calls = [(index, entry) for index, entry in enumerate(raw["syscalls"])
             if entry[0] in ("dup2", "dup3")]
    if slot == target:
        assert not calls
    else:
        (index, event), = calls
        assert event[1:] == [slot, target, -1 if status == "badfd" else target, 9 if status == "badfd" else 0]
        following = raw["syscalls"][index + 1]
        assert (following == ["close", slot, None, 0, 0]) == (move and status == "ok")


def projections(trace):
    """Extract each exact observation boundary independently of raw status encodings."""
    index, = [i for i, row in enumerate(trace) if row[0] == "transfer"]
    after = trace[index + 1:]
    return {
        "target_followup_bytes": tuple(row[-1] for row in (after[3], after[5]) if row[-2] == 1),
        "transfer_status": trace[index][3],
        "ownership_lifecycle": tuple(after[i][3] for i in (0, 1, 4, 6, 7, 8)),
        "complete_trace": trace,
    }


def partition(candidates):
    """Compare all ordered offers, including self, to an independent cardinality count."""
    totals, groups = {}, {}
    for projection in PROJECTIONS:
        values = {name: scope[projection] for name, scope in candidates.items()}
        matches, misleading = 0, []
        for a, b in product(values, repeat=2):
            if values[a] == values[b]:
                matches += 1
                if candidates[a]["complete_trace"] != candidates[b]["complete_trace"]:
                    misleading.append((a, b))
        classes = Counter(values.values())
        assert matches == sum(count ** 2 for count in classes.values())
        groups[projection] = list({value: [name for name in values if values[name] == value]
                                   for value in values.values()}.values())
        totals[projection] = {
            "pairs": len(values) ** 2, "match": matches, "different": len(values) ** 2 - matches,
            "misleading_pairs": len(misleading), "first_misleading": misleading[0] if misleading else None,
        }
    return totals, groups


def check(raw):
    receipts = raw["lanes"]
    assert len(receipts) == 7
    assert raw["baseline"] == PLAN["baseline"]
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    counts, exact, moves, board = Counter(), {}, Counter(), {}
    for shape, spec in PLAN["request_shapes"].items():
        exact[shape], board[shape] = {}, {}
        for payload, source in PLAN["payload_ascii"].items():
            eligible_projections = {}
            for name, lane in receipts.items():
                wasi = name.startswith("wasm32")
                move = name.endswith("/move")
                row = lane[shape][payload]
                trace_shape(row, spec)
                trace = normalize(row, wasi)
                counts["lanes_checked"] += 1
                expected_data = [source.encode("ascii").hex(), PLAN["destination_ascii"].encode("ascii").hex()]
                assert row["file_bytes"] == expected_data
                model, offsets = derive(trace, source, PLAN["destination_ascii"], move, allow_vacant=not wasi)
                assert (trace, row["parent_offsets"]) == (model, offsets), (name, shape, payload, trace)
                if wasi:
                    host = verify_wasi(trace, row)
                    exact[shape][payload] = (row["parent_offsets"], host)
                    if shape == "live_distinct":
                        assert trace == derive(trace, source, PLAN["destination_ascii"], move, allow_vacant=True)[0]
                    counts["wasi_imports_checked"] += len(row["calls"])
                elif "syscalls" in row:
                    verify_qemu(row, trace, move)
                    counts["qemu_syscall_rows_retained"] += len(row["syscalls"])
                    counts["qemu_read_results_checked"] += sum(e[0] == "read" for e in row["syscalls"])
                    counts["qemu_dup_results_checked"] += sum(e[0] in ("dup2", "dup3") for e in row["syscalls"])
                eligible_projections[name] = projections(trace)
            if (eligible_projections["linux-x86_64-gcc/move"]["complete_trace"]
                    == eligible_projections["wasm32-clang-node-wasi/move"]["complete_trace"]):
                moves["same"] += 1
            else:
                moves["different"] += 1
            totals, groups = partition(eligible_projections)
            board[shape][payload] = {"pairs": totals, "classes": groups}
    for name, control in raw["omitted"].items():
        assert name in PLAN["payload_ascii"] and control["error"] == "LinkError" and control["calls"] == []
        assert control["parent_offsets"] == [0, 0] and control["finalHost"] == ["source", "destination"]
    counts["omitted_import_controls"] = len(raw["omitted"])
    totals = {}
    for projection in PROJECTIONS:
        rows = [entry["pairs"][projection] for items in board.values() for entry in items.values()]
        totals[projection] = {key: sum(row[key] for row in rows)
                              for key in ("pairs", "match", "different", "misleading_pairs")}
    return {"checked": dict(counts), "cross_target_moves": dict(moves), "projections": totals,
            "matrix": board, "wasi_host_renumber": exact}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    body = args.raw.read_bytes()
    if args.raw.suffix == ".gz":
        body = gzip.decompress(body)
    print(json.dumps(check(json.loads(body)), indent=2, sort_keys=True))
