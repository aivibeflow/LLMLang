"""Cross-check U124 test output with the published, independent JSON dumps.

The reviewed digest covers the original projections, outcomes and converted
provider selection. Recompute the added identities and candidate catalog
separately. This check grants no release or syscall authorization.
"""
import argparse
from collections import Counter
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from draft.build.server.tests.syscall_coverage import load_registry

PACKAGES = ROOT / "draft" / "packages"
SCHEMA = "llmlang-syscall-consumer-projection/v1"
REVIEWED = "c74d442af443ff1dd52372751fc0cd6741989ec0cc6ad833dec6fdbc61584aeb"


def digest(value, *, domain=None):
    encoded = json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    prefix = b"" if domain is None else domain.encode() + b"\0"
    return hashlib.sha256(prefix + encoded.encode()).hexdigest()


def unique(entries):
    rows = {}
    for key, value in entries:
        if key in rows:
            raise ValueError(f"duplicate key {key}")
        rows[key] = value
    return rows


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def canonical_identity(function, projection):
    """Reconstruct both domain-separated preimages from their original inputs."""
    if "kind" in projection:
        raise ValueError("the projection cannot override the adapter kind")
    envelope = {"encoding_version": 1, "body": {"kind": "syscall_adapter", **projection}}
    body_hash = digest(envelope, domain="llmlang-semantic-ast/v1")
    implementation = {
        "function_signature_hash": function["functionSignatureHash"],
        "body_hash": body_hash,
        "provided_contract_hash": function["providedContractHash"],
    }
    if function["arch"] or function["os"]:
        implementation.update(arch=function["arch"], os=function["os"])
    return {
        "body_hash": body_hash,
        "impl_hash": digest(implementation, domain="llmlang-implementation/v2"),
    }


def candidate_catalog_digest(registry, identities, selected):
    """Re-key the historical ADR-059 facts without modifying the source registry."""
    candidate = deepcopy(registry)
    candidate["legacy_builtin_implementations"] = {}
    wrappers = candidate.pop("wrappers")
    for entry in wrappers.values():
        entry["primitive_implementation_hash"] = selected["builtin.syscall"]
        mode = entry["outcome"].get("mode")
        if isinstance(mode, dict) and "trap_implementation_hash" in mode:
            mode["trap_implementation_hash"] = selected["builtin.trap"]
    candidate["wrappers"] = unique(
        (identities[key]["impl_hash"], entry) for key, entry in wrappers.items()
    )
    return digest(candidate)


def check_candidates(rows, functions, registry, selected, identities, candidate):
    if not isinstance(identities, dict) or identities.keys() != rows.keys():
        raise ValueError("canonical identities must cover exactly the projected implementations")
    for key, row in rows.items():
        if identities[key] != canonical_identity(functions[key], row["projection"]):
            raise ValueError(f"{row['name']}: canonical BodyHash or ImplHash mismatch")
    if candidate != candidate_catalog_digest(registry, identities, selected):
        raise ValueError("candidate syscall catalog digest mismatch")


def check_row(schema, function, entry, binding, row):
    body = row["projection"]
    name = entry["syscall"]
    # The Protobuf text dump omits the zero-valued syscall number for read.
    number = entry.get("number", 0)
    outcome = entry["outcome"]
    control = outcome["mode"] if outcome["kind"] == "dedicated_continuation" else None
    expected = {
        "name": name, "number": number, "mode": name if control else "ordinary",
        "signature": function["functionSignatureHash"], "contract": entry["provided_contract_hash"],
        "outcome_class": outcome["kind"], "outcome_digest": digest(outcome),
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
    if trap != ("builtin.trap" if control and "trap_implementation_hash" in control else None):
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
    registry = load_registry()
    if report["historical_catalog"] != f"syscall catalog {digest(registry)}":
        raise ValueError("historical syscall catalog differs from package rules")
    entries = registry["wrappers"]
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
    original = report.copy()
    identities = original.pop("canonical_identities", None)
    candidate = original.pop("candidate_catalog_digest", None)
    if digest(original) != REVIEWED:
        raise ValueError("unexpected projection report digest, review the changed rows")
    check_candidates(rows, functions, registry, report["selected_implementations"], identities, candidate)
    print(f"Checked {len(rows)} syscall projections and identities, {len(bindings)} bound interfaces "
          f"({REVIEWED}), candidate catalog {candidate}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    try:
        check(read(parser.parse_args().report))
    except (ValueError, KeyError, TypeError, AttributeError, OSError) as exc:
        parser.exit(1, f"Invalid syscall projection evidence — {exc}\n")
