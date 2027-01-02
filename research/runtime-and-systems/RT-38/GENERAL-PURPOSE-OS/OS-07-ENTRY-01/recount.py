"""Recount published rows and command time without another emulation."""

from collections import Counter
import json
from pathlib import Path

root = Path(__file__).resolve().parent / "raw"


def read(name):
    return [json.loads(row) for row in (root / name).read_bytes().splitlines()]


records = read("raw.jsonl")
commands = read("commands.jsonl")
print("revision", records[0]["subject"]["revision"])
print("exits", [c["exit"] for c in commands])
print("command ns", [c["elapsed_ns"] for c in commands])
print("total ns", sum(c["elapsed_ns"] for c in commands))
rows = [r for r in records if "site" in r]
for label, group in (("client", rows[:23]), ("control", rows[23:])):
    print(label, len(group), dict(Counter(r["callee"] for r in group)))
print("observed selector values", sorted({r["argument"] for r in rows[:23]}))
print("dispatch", [r["site"] for r in rows if r["callee"] == "handleSyscall"])
if (root / "check.json").exists():
    print("audit", read("check.json"))
