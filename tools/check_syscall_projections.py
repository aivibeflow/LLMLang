"""Cross-check U124 test output with the published, independent JSON dumps.

The reviewed digest covers the complete report, including each outcome and the
converted provider's selection. Refresh it only after reviewing the changed
rows. This check grants no AST admission, release or syscall authorization.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

PACKAGES = Path(__file__).resolve().parents[1] / "draft" / "packages"
SCHEMA = "llmlang-syscall-consumer-projection/v1"
REVIEWED = "c74d442af443ff1dd52372751fc0cd6741989ec0cc6ad833dec6fdbc61584aeb"


def digest(value):
    encoded = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(encoded.encode()).hexdigest()


def unique(entries):
    rows = {}
    for key, value in entries:
        if key in rows:
            raise ValueError(f"duplicate key {key}")
        rows[key] = value
    return rows


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def check_row(schema, function, entry, binding, row):
    body = row["projection"]
    name = entry["syscall"]
    # The Protobuf text dump omits the zero-valued syscall number for read.
    number = entry.get("number", 0)
    outcome = entry["outcome"]
    control = outcome.get("continuation")
    expected = {
        "name": name, "number": number, "mode": name if control else "ordinary",
        "signature": function["functionSignatureHash"], "contract": entry["providedContractHash"],
        "outcome_class": outcome["kind"],
    }
    if any(row[key] != value for key, value in expected.items()):
        raise ValueError(f"{name}: declaration or outcome mismatch")
    if (function["arch"], function["os"], function["providedContractHash"]) != (
        "x86_64", "linux", expected["contract"]
    ):
        raise ValueError(f"{name}: target or provided contract mismatch")
    if binding != (None if control else f"syscalls.{name}"):
        raise ValueError(f"{name}: wrong ordinary or dedicated binding")
    if body["number_operand"] != number or body["call"]["qualified_interface"] != "builtin.syscall":
        raise ValueError(f"{name}: wrong builtin or number operand")
    transfer = body["transfer"]
    if transfer["kind"] != (control["kind"] if control else "return"):
        raise ValueError(f"{name}: wrong continuation")
    trap = transfer.get("on_return", {}).get("qualified_interface")
    if trap != ("builtin.trap" if control and "trapImplementationHash" in control else None):
        raise ValueError(f"{name}: wrong fallback")
    if len(body["words"]) != 6 or digest([schema, body]) != row["projection_digest"]:
        raise ValueError(f"{name}: invalid word count or projection digest")


def check(report):
    if report["schema"] != SCHEMA:
        raise ValueError("unknown projection schema")
    for package, field in (("syscalls", "package_snapshot"), ("builtin", "historical_provider_snapshot")):
        if read(PACKAGES / package / "package.json")["snapshot_id"] != report[field]:
            raise ValueError(f"wrong original {package} snapshot")

    def table(name):
        return read(PACKAGES / "syscalls" / f"{name}.json")

    functions = unique((r["implHash"], r) for r in table("functions"))
    facts = [r["predicate"]["syscallBoundary"] for r in table("contract_rules") if r["kind"] == "syscall_boundary"]
    entries = unique((r["implementationHash"], r["entry"]["recorded"]) for r in facts)
    names = unique((r["interfaceHash"], r["name"]) for r in table("interfaces"))
    bindings = unique((r["implHash"], names[r["interfaceHash"]]) for r in table("bindings"))
    rows = report["rows"]
    if not functions or functions.keys() != entries.keys() or functions.keys() != rows.keys():
        raise ValueError("functions, boundary declarations and projections must cover the same identities")
    for key, row in rows.items():
        check_row(SCHEMA, functions[key], entries[key], bindings.get(key), row)
    modes = Counter(row["mode"] for row in rows.values())
    if report["modes"] != modes or not bindings.keys() <= rows.keys():
        raise ValueError("invalid binding or continuation inventory")
    if digest(report) != REVIEWED:
        raise ValueError("unexpected projection report digest, review the changed rows")
    print(f"Checked {len(rows)} syscall projections and {len(bindings)} bound interfaces ({REVIEWED}).")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    try:
        check(read(parser.parse_args().report))
    except (ValueError, KeyError, TypeError, AttributeError, OSError) as exc:
        parser.exit(1, f"Invalid syscall projection evidence — {exc}\n")
