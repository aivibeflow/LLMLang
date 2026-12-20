"""Reuse the private-storage discipline under a T09-specific commitment domain."""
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

BASELINE = (HERE / "baseline").read_text().strip()
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
AXES = tuple(entry["name"] for entry in PROTOCOL["axes"])
STARTERS = tuple(PROTOCOL["starters"])
INVENTORY = ["exact first semantic command and returned reply", "unchanged stock and orders on cached access",
             "immutable first envelope with only permitted metadata effects", "native domain call boundary",
             "selected change and omitted-policy discriminator"]


def commitment(entry):
    salt = bytes.fromhex(entry["salt"])
    assert len(salt) == 32
    return sha256(b"LLMLang:T09:journal:v1\x00" + salt + canonical(entry["case"])).hexdigest()


def sealed_roster(records):
    items = [{"id": entry["case"]["id"], "sha256": commitment(entry)} for entry in records]
    return {"commitment_format": "LLMLang:T09:journal:v1; per-case random 256-bit salt",
            "cases": sorted(items, key=itemgetter("id"))}
