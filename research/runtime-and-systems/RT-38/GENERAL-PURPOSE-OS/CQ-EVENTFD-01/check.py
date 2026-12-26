"""Reconstruct whole batches from absolute tickets and a request ledger."""

import errno
import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import pinned


def image(capacity, cursor, entries):
    # Independent wire encoding by little-endian fields and physical ticket.
    slots = [bytes(20)] * capacity
    for ticket, request, generation, payload_epoch in entries:
        slots[ticket % capacity] = (
            request.to_bytes(2, "little") + generation.to_bytes(2, "little")
            + bytes([request, payload_epoch] * 8)
        )
    return (bytes([cursor % 256]) + b"".join(slots)).hex()


def expected(profile, generation, start, fault, verdict, source):
    capacity = profile["capacity"]
    offered = [[i, generation] for i in range(1, profile["offered"] + 1)]
    admitted = offered[:capacity]
    size = len(admitted)
    first = start + (generation - 1) * size
    end = first + size
    replies = admitted[::-1]
    entries = [(first + i, key[0], generation, generation)
               for i, key in enumerate(replies)]
    if fault == "stale-generation":
        entries[0] = (first, size, generation - 1, generation)
    if fault == "duplicate-record":
        entries[1] = (first + 1, size, generation, generation)

    drained = {None: size, "omit-signal": 0, "count-as-depth": 1,
               "duplicate-record": 1, "stale-generation": 0}[fault]
    completed = replies[:drained]
    empty = [[], {"errno": errno.EAGAIN}]
    credits = size if profile["policy"] == "each" else 1
    return dict(
        source=source, profile=profile["name"], generation=generation, fault=fault,
        accepted=admitted, refused=offered[capacity:], head=first % 256,
        before=image(capacity, first, []), initial=empty, child_exit=0,
        published=image(capacity, end, entries),
        notification=empty if fault == "omit-signal" else [[1], credits],
        reset=empty, completed=completed, retained=[k for k in admitted if k not in completed],
        next_head=(first + drained) % 256, after=image(capacity, end, entries[drained:]),
        verdict=verdict,
    )


def ledger(cases, source):
    profiles = {p["name"]: p for p in cases["profiles"]}
    rows = [
        expected(profile, epoch, cases["start"], None, "ok", source)
        for profile in cases["profiles"]
        for epoch in range(1, profile["rounds"] + 1)
    ]
    for name, fault, outcome in cases["faults"]:
        rows.append(expected(profiles[name], 1, cases["start"], fault, outcome, source))
    return rows


def compare(rows, reference):
    if len(rows) != len(reference):
        raise ValueError("wrong attempt count")
    for index, (row, target) in enumerate(zip(rows, reference), 1):
        if row.keys() != target.keys():
            raise ValueError(f"row {index} fields")
        for field, value in target.items():
            if json.dumps(row[field], sort_keys=True) != json.dumps(value, sort_keys=True):
                raise ValueError(f"row {index} mismatch in {field}")


def controls(rows, reference):
    changed = {
        "omit": rows[:-1], "duplicate": rows + rows[:1], "swap": [rows[1], rows[0], *rows[2:]],
        "hash": deepcopy(rows), "epoch": deepcopy(rows), "verdict": deepcopy(rows),
        "credit": deepcopy(rows), "payload": deepcopy(rows), "reservation": deepcopy(rows),
    }
    changed["hash"][0]["source"]["sha256"]["host.py"] = "0" * 64
    changed["epoch"][0]["completed"][0][1] = 0
    changed["verdict"][0]["verdict"] = "silent"
    changed["credit"][0]["notification"][1] += 1
    changed["reservation"][0]["refused"].clear()
    wire = bytearray.fromhex(rows[0]["published"])
    wire[-1] ^= 1
    changed["payload"][0]["published"] = wire.hex()
    for name, sample in changed.items():
        try:
            compare(sample, reference)
        except ValueError:
            continue
        raise ValueError(f"accepted mutation {name}")
    return list(changed)


def unique_keys(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate JSON key")
    return dict(pairs)


if __name__ == "__main__":
    fixture, provenance = pinned()
    attempts = [json.loads(line, object_pairs_hook=unique_keys)
                for line in Path(sys.argv[2]).read_text().splitlines()]
    oracle = ledger(fixture, provenance)
    compare(attempts, oracle)
    rejected = controls(attempts, oracle)
    summary = [
        dict(profile=r["profile"], generation=r["generation"], fault=r["fault"],
             verdict=r["verdict"], credits=r["notification"][1],
             admitted=len(r["accepted"]), refused=len(r["refused"]),
             delivered=len(r["completed"]), retained=len(r["retained"]))
        for r in attempts
    ]
    print(json.dumps(dict(source=provenance, rows=summary, rejected=rejected), sort_keys=True))
