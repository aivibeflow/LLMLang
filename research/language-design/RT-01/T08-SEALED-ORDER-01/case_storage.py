"""Use the existing organizer storage discipline with a distinct T08 commitment domain."""
from hashlib import sha256
import json
from operator import itemgetter
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
CUSTODY = runpy.run_path(str(HERE.parent / "T07-SEALED-STOCK-01" / "custody.py"))
canonical = CUSTODY["canonical"]
private_read = CUSTODY["private_read"]
private_write = CUSTODY["private_write"]
restricted = CUSTODY["restricted"]

BASELINE = (HERE / "baseline").read_text().strip()
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
AXES = tuple(entry["name"] for entry in PROTOCOL["axes"])
STARTERS = tuple(PROTOCOL["starters"])
INVENTORY = (
    "exact pricing and immutable quote per generation", "whole-state refusal frame",
    "distinct status tags and precedence", "stock derived from held and sold orders",
    "actual inherited starter before activating policy", "selected change and designated omission control",
)


def commitment(record):
    salt = bytes.fromhex(record["salt"])
    assert len(salt) == 32
    return sha256(b"LLMLang:T08:order:v1\x00" + salt + canonical(record["case"])).hexdigest()

def sealed_roster(records):
    items = [{"id": entry["case"]["id"], "sha256": commitment(entry)} for entry in records]
    return {"commitment_format": "LLMLang:T08:order:v1; per-case random 256-bit salt",
            "cases": sorted(items, key=itemgetter("id"))}
