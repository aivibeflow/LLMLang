"""Reuse pinned restricted custody without modifying module search paths."""
from hashlib import sha256
import importlib.util
import json
from operator import itemgetter
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "t07_sealed_custody", HERE.parent / "T07-SEALED-STOCK-01/custody.py")
custody = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(custody)
canonical, private_read = custody.canonical, custody.private_read
private_write, restricted = custody.private_write, custody.restricted

PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BASELINE = PROTOCOL["baseline"]
AXES = tuple(entry["name"] for entry in PROTOCOL["axes"])
STARTERS = tuple(PROTOCOL["starters"])
INVENTORY = ["ordered first payload and exact replay", "aggregate stock and unchanged failure frames",
             "one basket rebate and stored quote", "actual old-basket and terminal stock operations",
             "selected rule boundary and distinguishing omission"]


def sealed_roster(records):
    cases = []
    for entry in records:
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        body = canonical(entry["case"])
        digest = sha256(b"LLMLang:T10:basket:v1\x00" + salt + body).hexdigest()
        cases.append({"id": entry["case"]["id"], "sha256": digest})
    return {"commitment_format": "LLMLang:T10:basket:v1; per-case random 256-bit salt",
            "cases": sorted(cases, key=itemgetter("id"))}
