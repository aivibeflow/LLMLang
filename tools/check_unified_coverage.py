"""Check the inventory against published bodies, independently of its generator."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT = ROOT / "draft/build/server/tests/fixtures/package_equivalence_snapshot.json"
GAPS = {"NOT_REPRESENTABLE", "UNSUPPORTED_BY_OLD_FRONTEND"}


def account(functions, inventory):
    expected = {}
    for package, function in functions:
        key = (package, function["implHash"])
        if key in expected:
            raise ValueError(f"duplicate publication row {key}")
        body = function.get("canonicalBody")
        expected[key] = (isinstance(body, dict) and "foreign" in body) or (
            not body and isinstance(function.get("cImport"), dict)
        )
    if not expected:
        raise ValueError("empty publication inventory")
    counts = Counter()
    gaps = Counter()
    for row in inventory:
        key = (row["package"], row["impl_hash"])
        if key not in expected:
            raise ValueError(f"unexpected or duplicate classification {key}")
        declaration = expected.pop(key)
        status = row["status"]
        if status not in GAPS | {"EQUIVALENT", "DECLARATION"}:
            raise ValueError(f"unknown status {status} for {key}")
        if (status == "DECLARATION") != declaration:
            raise ValueError(f"declaration/body mismatch for {key}")
        if bool(row["reason"].strip()) != (status != "EQUIVALENT"):
            raise ValueError(f"inconsistent reason for {key}")
        if status == "EQUIVALENT":
            digest = row.get("body_hash")
            if not isinstance(digest, str) or not re.fullmatch("[0-9a-f]{64}", digest):
                raise ValueError(f"missing or invalid matched BodyHash for {key}")
        elif "body_hash" in row:
            raise ValueError(f"unexpected matched BodyHash for {key}")
        counts[status] += 1
        if status in GAPS:
            gaps[key[0]] += 1
    if expected:
        raise ValueError(f"missing classifications for {len(expected)} functions including {min(expected)}")
    return counts, gaps


def bootstrap_gaps(inventory):
    """Group first diagnostics without hiding the independent classification."""
    diagnostics = Counter()
    candidates = []
    for row in inventory:
        needed = row["package"].startswith("packages/bootstrap_") and row["status"] in GAPS
        if not needed:
            if "callable_probe" in row:
                raise ValueError(f"unexpected bootstrap probe for {row['impl_hash']}")
            continue
        probe = row.get("callable_probe")
        if isinstance(probe, dict) and len(probe) == 1:
            reason = probe.get("diagnostic")
            if isinstance(reason, str):
                # The per-body record retains the source location.
                message = re.sub(r"^callable body line \d+, column \d+:", "", reason).strip()
                if message:
                    diagnostics[message] += 1
                    continue
            digest = probe.get("body_hash")
            if isinstance(digest, str) and re.fullmatch("[0-9a-f]{64}", digest):
                candidates.append({"package": row["package"], "impl_hash": row["impl_hash"], "body_hash": digest})
                continue
        raise ValueError(f"missing or invalid bootstrap probe for {row['impl_hash']}")
    return {"first_diagnostics": diagnostics, "candidate_only": candidates}


def framing_replacements(base, rows):
    """Check the binary roster, without crediting a correction as equivalence."""
    tests = base / "build/server/tests"
    sys.path.insert(0, str(tests))
    try:
        from bootstrap_current_unified_boundary_e2e import archived_function_rows
        from framing_contract_pins import PINS
    finally:
        sys.path.remove(str(tests))
    label = "packages/bootstrap_spg_framing"
    original = {r["impl_hash"]: r for r in rows if r["package"] == label}
    current = archived_function_rows(base / label)
    fixture = json.loads((tests / "fixtures/framing_readiness.json").read_bytes())
    if (len(original) != 55 or len(PINS) != len(current) or len(current) != 55
            or {pin[:4] for pin in original} != PINS.keys()
            or set(PINS.values()) != current.keys() or current.keys() & original.keys()):
        raise ValueError("framing replacement inventory drift")
    gaps = {pin for pin, r in original.items() if r["status"] in GAPS}
    if len(gaps) != 5 or {pin[:4] for pin in gaps} != fixture["rows"].keys():
        raise ValueError("unaccounted framing refusal")
    for key, pair in fixture["rows"].items():
        active = pair["active"]
        if (pair["original"]["implHash"] not in gaps or not pair["original"]["implHash"].startswith(key)
                or PINS[key] != active["implHash"]
                or current[PINS[key]][:5] != tuple(active[k] for k in (
                    "functionSignatureHash", "bodyHash", "providedContractHash", "arch", "os"))):
            raise ValueError("incorrect replacement for " + key)
    return {"retired": len(original), "current": len(current), "corrected_refusals": len(gaps)}


def catalog_inventory(base):
    """Count stored occurrences per selection, including independent provider profiles."""
    tests = base / "build/server/tests"
    sys.path.insert(0, str(tests))
    try:
        from bootstrap_current_unified_boundary_e2e import archived_function_rows
        from bootstrap_spg_framing_e2e import MAGIC, canonical_row_digest, frames, independent_decoder, logical_dump_row
    finally:
        sys.path.remove(str(tests))

    owner = "bootstrap_scalar_stdio"
    fixture = tests / "fixtures" / owner
    retired = {r["implHash"] for r in json.loads((fixture / "functions.json").read_bytes())}
    proofs = json.loads((tests / "fixtures/stdio_proofs.json").read_bytes())
    current = archived_function_rows(base / "packages" / owner)
    if (len(retired) != 4 or len(current) != 4 or retired.intersection(current)
            or proofs.keys() != {"stdin", "stdout", "read", "write_all"}
            or {p["implementation"] for p in proofs.values()} != current.keys()):
        raise ValueError("stdio replacement inventory drift")

    decode = independent_decoder()
    totals = Counter()
    detached = {}
    literal_owners = Counter()
    for tree in ("packages", "examples"):
        for path in sorted((base / tree).rglob("functions.dump")):
            root = path.parent
            label = root.relative_to(base).as_posix()

            def records(table):
                return list(frames((root / (table + ".dump")).read_bytes()))

            def rows(table):
                items = json.loads((root / (table + ".json")).read_bytes())
                stored = Counter(block[8:40] for block in records(table))
                for item in items:
                    logical = logical_dump_row(item)
                    if table == "bindings":
                        key = ":".join(item[field] for field in ("versionHash", "interfaceHash", "arch", "os"))
                    else:
                        key = item[{"versions": "versionHash", "functions": "implHash",
                                    "verification_obligations": "obligationHash"}[table]]
                    body = item.get("canonicalBody")
                    if isinstance(body, dict) and "foreign" in body:
                        logical["canonical_body"] = {"foreign": logical_dump_row(body["foreign"])}
                    stored[canonical_row_digest(key, logical)] -= 1
                if any(stored.values()):
                    raise ValueError(f"{label}: {table} row digests differ from dump")
                return items

            totals["roots"] += 1
            if (root / "manifest.pb").is_file():
                for table in ("functions", "bindings", "verification_obligations", "imports"):
                    for block in records(table):
                        raw = decode(MAGIC + block)
                        if any(pin.encode() in raw for pin in retired):
                            raise ValueError(f"{label}: retired stdio pin in {table}")
                totals["unified"] += len(records("functions"))
                continue

            if owner in json.loads((root / "manifest.json").read_bytes())["dependencies"]:
                raise ValueError(f"{label}: stale V15 stdio selection")
            version = json.loads((root / "package.json").read_bytes())["selection"]["version"]
            selected, = (v["versionHash"] for v in rows("versions") if v["version"] == version)
            functions = rows("functions")
            local = {row["implHash"] for row in functions}
            bound = {row["implHash"] for row in rows("bindings") if row["versionHash"] == selected}
            if not bound <= local or len(local) != len(functions) or local & retired:
                raise ValueError(f"{label}: invalid function roster")
            edges = [(row["callerImplHash"], row["calleeImplHash"]) for row in rows("verification_obligations")
                     if row["kind"] == "call_compatibility"]
            if any(callee in retired for _, callee in edges):
                raise ValueError(f"{label}: stale stdio call")
            reached = set(bound)
            while extra := {dst for src, dst in edges if src in reached and dst in local} - reached:
                reached.update(extra)
            totals["bound"] += len(bound)
            totals["private"] += len(reached - bound)
            if local - reached:
                detached[label] = sorted(local - reached)
            for row in functions:
                body = row.get("canonicalBody")
                if not isinstance(body, str):
                    continue
                for pin in retired:
                    if body.count(pin) != body.count("llmlang_native::llmlang_source_" + pin):
                        raise ValueError(f"{label}: unexpected reference to {pin}")
                    if pin in body:
                        literal_owners[label + "/" + row["implHash"]] += body.count(pin)
    # Only these exact source rows contain past launcher symbol substitutions.
    compiler = "packages/bootstrap_rust_compiller/"
    if literal_owners != {
        compiler + "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1": 12,
        compiler + "bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238": 8,
        compiler + "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26": 4,
    }:
        raise ValueError("review changed historical stdio symbol references")
    return dict(totals, detached=detached, historical_symbol_literals=literal_owners,
                stdio_replaced=len(retired))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bootstrap-gaps", action="store_true",
                        help="also report first callable diagnostics and candidate-only hashes for bootstrap gaps")
    parser.add_argument("--require-complete", action="store_true",
                        help="fail on any body without matching canonical projections")
    args = parser.parse_args()
    base = ROOT / "draft"
    sources = [
        (path.parent.relative_to(base).as_posix(), row)
        for directory in ("examples", "packages")
        for path in sorted((base / directory).glob("*/functions.json"))
        for row in json.loads(path.read_text(encoding="utf-8"))
    ]
    try:
        for owner in ("bootstrap_spg_framing", "bootstrap_scalar_stdio"):
            fixture = SNAPSHOT.parent / owner / "functions.json"
            sources.extend(("packages/" + owner, row) for row in json.loads(fixture.read_bytes()))
        rows = json.loads(SNAPSHOT.read_text(encoding="utf-8"))["rows"]
        counts, gaps = account(sources, rows)
        probes = bootstrap_gaps(rows)
        framing = framing_replacements(base, rows)
        catalog = catalog_inventory(base)
    except (ValueError, KeyError, TypeError, OSError) as exc:
        sys.exit(f"Invalid unified coverage evidence — {exc}")
    summary = {"rows": sum(counts.values()), "status": counts, "gaps": gaps, "framing": framing, "catalog": catalog}
    if args.bootstrap_gaps:
        summary["bootstrap"] = probes
    print(json.dumps(summary, sort_keys=True))
    if args.require_complete and gaps:
        sys.exit(f"{sum(gaps.values())} historical comparisons lack equivalence. Corrections are checked separately.")


if __name__ == "__main__":
    main()
