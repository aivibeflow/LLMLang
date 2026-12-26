"""Retain each single change and require rejection by the trace checker."""
import json
from pathlib import Path
import sys
from check import verify
from pin import provenance


def mutations(lines):
    yield "omit", lines[1:]
    yield "duplicate", lines[:1] + lines
    yield "order", [lines[1], lines[0]] + lines[2:]
    edits = [
        ("revision", 0, "revision", "0" * 40),
        ("subject", 0, "client", "B"),
        ("override", 17, "target", "J"),
        ("relaunch", 9, "starts", 1),
        ("reply", 0, "messages", json.loads(lines[0])["messages"][:-1]),
        ("authority", 0, "messages", json.loads(lines[0])["messages"]),
        ("verdict", 0, "verdict", "denied"),
    ]
    for label, index, field, value in edits:
        changed = lines.copy()
        row = json.loads(lines[index])
        if label == "authority":
            value[0][-1] = "write"
        row[field] = value
        changed[index] = json.dumps(row, sort_keys=True)
        yield label, changed


if __name__ == "__main__":
    lines = Path(sys.argv[1]).read_text().splitlines()
    meta = provenance()
    verify(lines, meta)
    failures = []
    for name, changed in mutations(lines):
        try:
            verify(changed, meta)
        except ValueError as error:
            result = str(error)
        else:
            result = "accepted"
            failures.append(name)
        print(json.dumps(dict(control=name, result=result, length=len(changed),
                              first_difference=next((i + 1 for i, (a, b) in
                              enumerate(zip(lines, changed)) if a != b), None))), flush=True)
    if failures:
        raise SystemExit(f"Undetected controls {failures}")
