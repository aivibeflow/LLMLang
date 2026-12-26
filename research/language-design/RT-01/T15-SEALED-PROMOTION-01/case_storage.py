"""Organizer storage and domain-separated T15 case commitments."""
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
INVENTORY = ["tag and amount", "eligible maxima and tie multiplicity", "actual repeated basket stock",
             "frozen ordered payload and normalized flags", "absence of effects on denied operations"]


def sealed_roster(records):
    cases = []
    for entry in records:
        salt = bytes.fromhex(entry["salt"])
        assert len(salt) == 32
        digest = sha256(b"LLMLang:T15:promotion:v1\x00" + salt + canonical(entry["case"])).hexdigest()
        cases.append({"id": entry["case"]["id"], "sha256": digest})
    return {"commitment_format": "LLMLang:T15:promotion:v1; per-case random 256-bit salt",
            "cases": sorted(cases, key=itemgetter("id"))}
