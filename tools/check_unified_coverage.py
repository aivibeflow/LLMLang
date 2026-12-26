"""Check the inventory against published bodies, independently of its generator."""
import argparse
from hashlib import sha256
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


def core_inventory(base, archived_function_rows):
    """Bind the two independent Linux profiles, including the private libc records."""
    receipt = json.loads((base / "build/server/tests/fixtures/core_publication.json").read_bytes())
    counts = {"builtin": (4, 4), "syscalls": (9, 9), "libc": (9, 6), "stdlib": (44, 42)}
    profiles = base / "packages/profiles"
    if receipt.keys() != counts.keys():
        raise ValueError("incomplete core provider graph")
    shared = archived_function_rows(profiles / "linux-framing/stdlib")
    for name, (stored, selected) in counts.items():
        root = profiles / ("linux-framing" if name in ("builtin", "syscalls") else "linux-core") / name
        item = receipt[name]
        files = {p.name: sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file()}
        if files != item["files"]:
            raise ValueError(f"{name}: core publication files differ")
        imports = {n + ":native_package": receipt[n]["version"] for n in ("builtin", "syscalls")
                   if name != "builtin" and name != n}
        if item["imports"] != imports:
            raise ValueError(f"{name}: stale core provider selection")
        wire = archived_function_rows(root)
        if name == "stdlib" and (len(shared) != 25 or not shared.items() <= wire.items()):
            raise ValueError("compiler stdlib providers changed")
        rows = item["functions"]
        if (len(wire) != stored or rows.keys() != wire.keys()
                or sum(r["selected"] for r in rows.values()) != selected):
            raise ValueError(f"{name}: core provider count drift")
        labeled = {r["implHash"] for r in json.loads((base / "packages" / name / "functions.json").read_bytes())}
        mapped = {r["labeled"] for r in rows.values() if r["labeled"]}
        if not mapped <= labeled or len(mapped) != (41 if name == "stdlib" else stored):
            raise ValueError(f"{name}: missing labeled core provider")
        for pin, entry in rows.items():
            signature, body, contract, arch, system, named = wire[pin]
            if (signature, body, contract, [arch, system], sha256(named.encode()).hexdigest()) != (
                    entry["signature"], entry["body"], entry["contract"], entry["scope"], entry["named"]):
                raise ValueError(f"{name}: changed core identity {pin}")
    return dict(stored=sum(n for n, _ in counts.values()), selected=sum(n for _, n in counts.values()))


def libm_inventory(base, archived_function_rows):
    """Keep the exact admitted subset separate from conditional hardware."""
    root = base / "packages/profiles/linux-core/libm"
    receipt = json.loads((base / "build/server/tests/fixtures/libm_publication.json").read_bytes())
    files = {p.name: sha256(p.read_bytes()).hexdigest() for p in root.iterdir() if p.is_file()}
    if files != receipt["files"] or receipt["imports"] or receipt["version"] != (
            "a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27"):
        raise ValueError("libm publication differs")
    numerical = json.loads((base / "reports/implementation-080-composed.json").read_bytes())["numerical"]
    pins = numerical["pins"]
    wire = archived_function_rows(root)
    if (len(pins) != 121 or len(wire) != 121 or wire.keys() != set(pins.values())
            or (numerical["status"], numerical["floating"], numerical["lanes"]) != ("VERIFIED", 362, 22)):
        raise ValueError("libm evidence differs")
    source = json.loads((base / "packages/libm/functions.json").read_bytes())
    admitted = {r["implHash"]: (r["arch"], r["os"]) for r in source
                if "asm_" not in r["canonicalBody"] and "cpu_supports(" not in r["canonicalBody"]}
    if (len(source) != 134 or pins.keys() != admitted.keys()
            or any(wire[pin][3:5] != admitted[old] for old, pin in pins.items())):
        raise ValueError("libm target or hardware boundary changed")
    return dict(stored=len(wire), hardware=len(source) - len(wire))


def darwin_inventory(base, archived_function_rows):
    """Tie all declaration identities and refused Darwin bodies to their live selections."""
    root = base / "packages/profiles/darwin"
    fixture = base / "build/server/tests/fixtures"
    report = json.loads((fixture / "darwin_publication.json").read_bytes())
    for name in ("darwin_io", "stdlib"):
        files = {p.name: sha256(p.read_bytes()).hexdigest() for p in (root / name).iterdir() if p.is_file()}
        if files != report[name]["files"]:
            raise ValueError(f"{name}: Darwin archive differs")
    system = report["darwin_io"]
    if (system["imports"] != {"System:shared_library_only": None} or system["verification"] != "NO_OBLIGATIONS"
            or system["runs"] or system["obligations"]):
        raise ValueError("Darwin declarations changed authority")
    wire = archived_function_rows(root / "darwin_io")
    source = json.loads((base / "packages/darwin_io/functions.json").read_bytes())
    mapping = system["declarations"]
    if (len(source) != 10 or len(wire) != 10 or mapping.keys() != {f["implHash"] for f in source}
            or wire.keys() != {d["implementation"] for d in mapping.values()}):
        raise ValueError("Darwin declaration mapping differs")
    for f in source:
        d = mapping[f["implHash"]]
        signature, _, contract, arch, os, _ = wire[d["implementation"]]
        if ((arch, os) != ("aarch64", "macos") or (arch, os) != (f["arch"], f["os"])
                or signature != f["functionSignatureHash"] or signature != d["signature"]
                or contract != f["providedContractHash"] or d["symbol"] != f["canonicalBody"]["foreign"]["symbol"]):
            raise ValueError("Darwin declaration scope or signature differs")
    portable = archived_function_rows(root / "stdlib")
    core = archived_function_rows(base / "packages/profiles/linux-core/stdlib")
    if (len(portable) != 21 or portable != {k: v for k, v in core.items() if v[3:5] == ("", "")}
            or report["stdlib"]["imports"] or report["stdlib"]["verification"] != "VERIFIED"):
        raise ValueError("portable stdlib closure differs")
    std = report["stdlib"]
    profile = {"abi": "macos-aarch64-c", "version": 1}
    names = {"stdlib.File", "stdlib.TransferError", "stdlib.OpenOptions"}
    if std["profile"] != profile or std["layouts"].keys() != names or std["structures"].keys() != names:
        raise ValueError("Darwin exact layout scope differs")

    def digest(domain, value):
        material = json.dumps(value, sort_keys=True, separators=(",", ":"))
        return sha256((domain + "\0" + material).encode()).hexdigest()

    for name in names:
        row = std["layouts"][name]
        layout = digest("llmlang-structure-layout/v2", [std["structures"][name], profile, row["geometry"]])
        if row["layout"] != layout or row["type"] != digest("llmlang-structure-type/v3", [layout]):
            raise ValueError(f"{name}: Darwin layout identity differs")
    rows = json.loads((base / "packages/stdlib/functions.json").read_bytes())
    mac = {f["implHash"] for f in rows if (f["arch"], f["os"]) == ("aarch64", "macos")}
    if len(mac) != 11 or mac != {v["labeled"] for v in report["refusals"]["candidates"].values()}:
        raise ValueError("Darwin File alternatives differ")

    def roles(package):
        directory = base / "packages" / package
        interfaces = {r["interfaceHash"]: r["name"]
                      for r in json.loads((directory / "interfaces.json").read_bytes())}
        return {interfaces[b["interfaceHash"]]: b["implHash"]
                for b in json.loads((directory / "bindings.json").read_bytes())
                if (b["arch"], b["os"]) == ("aarch64", "macos")}

    providers = {name: mapping[pin]["implementation"] for name, pin in roles("darwin_io").items()}
    candidates = report["refusals"]["candidates"]
    bodies = {r["implHash"]: r["canonicalBody"] for r in rows}
    filenames = {name.split(".")[-1]: pin for name, pin in roles("stdlib").items()}
    if len(candidates) != 11 or filenames != {name: r["labeled"] for name, r in candidates.items()}:
        raise ValueError("Darwin File role changed")
    for name, candidate in candidates.items():
        calls = re.findall(r"darwin_io\s*::\s*(\w+)", bodies[candidate["labeled"]])
        required = {"darwin_io." + role for role in calls}
        if (candidate["status"] != "REQUIRES_PROOF" or not candidate["requirements"]
                or not re.fullmatch(r"[a-f0-9]{64}", candidate["source_digest"])
                or candidate["providers"] != {role: providers[role] for role in required}):
            raise ValueError(f"Darwin File {name} proof request differs")
    local = report["local_lemmas"]
    pins = local["pins"]
    sources = {k: r["source_digest"] for k, r in candidates.items() if k != "dispose"}
    loops = {"write_all", "read_exact"}
    if (local["sources"] != sources or {n for v in pins.values() for n in v["owners"]} != sources.keys()
            or len(pins) != 15 or any(set(pins[n]["owners"]) != loops
                                      for n in ("advance", "suffix", "partial", "finished", "length"))
            or local["obligations"] != 30 or local["runs"] != 60 or local["linux"] != "MissingImplementation"
            or local["mutations"] != {n: ["body-postcondition"] for n in (
                "zero", "excess", "wrong_partial", "wrong_errno", "wrong_open", "skip")}):
        raise ValueError("Darwin local proof scope differs")
    if any(pin["implementation"] in wire or pin["implementation"] in portable for pin in pins.values()):
        raise ValueError("Darwin local proof helper leaked into a product selection")
    return dict(declarations=len(wire), portable=len(portable), refused=len(mac))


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

    compiler = "bootstrap_rust_compiller"
    archive = tests / "fixtures" / compiler
    original = {row["implHash"] for row in json.loads((archive / "functions.json").read_bytes())}
    publication = json.loads((tests / "fixtures/compiler_publication.json").read_bytes())
    pins = publication["rows"]
    live = base / "packages" / compiler
    wire = archived_function_rows(live)
    if (len(original) != 33 or len(wire) != len(pins) or len(wire) != 35
            or {row["prior"] for row in pins.values() if row["prior"]} != original
            or {row["implementation"] for row in pins.values()} != wire.keys()
            or wire.keys() & original):
        raise ValueError("compiler replacement inventory drift")
    retired.update(original)
    for name, row in pins.items():
        _, body, contract, _, _, named = wire[row["implementation"]]
        if (body, contract, sha256(named.encode()).hexdigest()) != (row["body"], row["contract"], row["named"]):
            raise ValueError(f"{name}: changed compiler identity")
        if sum(named.count(pin) for pin in retired) != row["historical_literals"]:
            raise ValueError(f"{name}: changed historical literal count")
    # The compiler receipt above counts historical stdio and compiler
    # literals only. Retired framing pins have no such exemption.
    framing = "bootstrap_spg_framing"
    archive = tests / "fixtures" / framing / "functions.json"
    retired_framing = {row["implHash"] for row in json.loads(archive.read_bytes())}
    retired.update(retired_framing)
    if len(retired_framing) != 55 or len(retired) != 92:
        raise ValueError("retired bootstrap implementation inventory drift")
    if publication["tables"].keys() != {"functions", "bindings", "verification_obligations", "verification_runs"}:
        raise ValueError("missing compiler table receipt")
    for table, report in publication["tables"].items():
        if sha256((live / (table + ".dump")).read_bytes()).hexdigest() != report["dump"]:
            raise ValueError(f"changed compiler {table} dump")
    # Both launchers embed historical projector literals. Check the
    # descriptor archive before exempting its function text from the
    # raw substring scan. All imports, bindings and obligations stay in it.
    descriptor = base / "packages/profiles/linux-descriptor-bootstrap" / compiler
    if sha256((descriptor / "functions.dump").read_bytes()).hexdigest() != (
            "103fb41d05de005174709d523665f2e28f91a86d279681bcc5ad49acdc723b5b"):
        raise ValueError("changed descriptor compiler functions dump")
    # This alternate graph predates the three selfbuild replacements.
    # Verify its actual preimage independently of today's ordinary product.
    archive = tests / "fixtures/descriptor_preimage"
    receipt = (archive / "compiler_publication.json").read_bytes()
    if sha256(receipt).hexdigest() != "a567aaa8f6aeb3bf210a710bf3f03cbe5f743f54dde1823c8d6ca83e4ff72486":
        raise ValueError("descriptor compiler preimage receipt drift")
    publication = json.loads(receipt)
    previous = publication["rows"]
    if pins.keys() != previous.keys() or {k for k in pins if pins[k] != previous[k]} != {"main", "operand_guard", "row_projector"}:
        raise ValueError("unexpected compiler selfbuild replacements")
    pins = previous
    wire = archived_function_rows(archive / compiler)
    if (sha256((archive / compiler / "functions.dump").read_bytes()).hexdigest()
            != publication["tables"]["functions"]["dump"]):
        raise ValueError("changed descriptor compiler preimage")
    variant = archived_function_rows(descriptor)
    executables = json.loads((base / "reports/implementation-080-descriptor-executables.json").read_bytes())
    changes = executables[compiler]["changes"]
    prefix = ("// stdlib " + publication["imports"]["stdlib:native_package"]
              + " inputs 4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477\n")
    headers = {(descriptor.parent / name, row["implementation"])
               for name, roles in ((compiler, ("run_frame", "main")),
                                   ("bootstrap_spg_framing", ("read_file", "write_bytes")))
               for role in roles for row in [executables[name]["changes"][role]]}
    if (set(changes) != {"run_frame", "main"} or variant.keys() & retired
            or wire.keys() - variant.keys() != {pins[k]["implementation"] for k in changes}
            or variant.keys() - wire.keys() != {r["implementation"] for r in changes.values()}):
        raise ValueError("descriptor compiler replacement inventory drift")
    for role, change in changes.items():
        prior = pins[role]["implementation"]
        text = ("// stdlib " + publication["imports"]["stdlib:native_package"]
                + " inputs 4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477\n" + wire[prior][-1])
        for row in changes.values():
            text = text.replace(row["previous"], row["implementation"])
        selected = variant[change["implementation"]]
        if change["previous"] != prior or selected[-1] != text or selected[1] != change["body"]:
            raise ValueError(f"{role}: changed descriptor compiler identity")
    decode = independent_decoder()
    totals = Counter()
    bodies, declarations = set(), set()
    detached = {}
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
                        projector = root in (live, descriptor) and table == "functions"
                        forbidden = retired_framing if projector else retired
                        if any(pin.encode() in raw for pin in forbidden):
                            raise ValueError(f"{label}: retired implementation pin in {table}")
                named = archived_function_rows(root)
                if named.keys() & retired:
                    raise ValueError(f"{label}: retired named implementation")
                totals["unified_selections"] += 1
                totals["unified"] += len(named)
                for pin, (*_, text) in named.items():
                    if (root, pin) in headers:
                        if not text.startswith(prefix + "{"):
                            raise ValueError(f"{label}: missing descriptor header {pin}")
                        text = text[len(prefix):]
                    if text.startswith("extern "):
                        declarations.add(pin)
                        totals["declarations"] += 1
                    elif text.startswith("{") and text.endswith("}"):
                        bodies.add(pin)
                        totals["bodies"] += 1
                    else:
                        raise ValueError(f"{label}: unclassified named row {pin}")
                continue

            if {owner, compiler, framing}.intersection(json.loads((root / "manifest.json").read_bytes())["dependencies"]):
                raise ValueError(f"{label}: stale V15 selection")
            version = json.loads((root / "package.json").read_bytes())["selection"]["version"]
            selected, = (v["versionHash"] for v in rows("versions") if v["version"] == version)
            functions = rows("functions")
            local = {row["implHash"] for row in functions}
            bound = {row["implHash"] for row in rows("bindings") if row["versionHash"] == selected}
            if not bound <= local or len(local) != len(functions) or local & retired:
                raise ValueError(f"{label}: invalid function roster")
            edges = [(row["callerImplHash"], row["calleeImplHash"]) for row in rows("verification_obligations")
                     if row["kind"] == "call_compatibility"]
            if any(caller in retired or callee in retired for caller, callee in edges):
                raise ValueError(f"{label}: stale implementation call")
            reached = set(bound)
            while extra := {dst for src, dst in edges if src in reached and dst in local} - reached:
                reached.update(extra)
            totals["labeled"] += len(local)
            totals["bound"] += len(bound)
            totals["private"] += len(reached - bound)
            if local - reached:
                detached[label] = sorted(local - reached)
            for row in functions:
                body = row.get("canonicalBody")
                if isinstance(body, str) and any(pin in body for pin in retired):
                    raise ValueError(f"{label}: unexpected historical implementation in labeled body")
    if bodies & declarations:
        raise ValueError("body and declaration share implementation identity")
    return dict(totals, distinct_bodies=len(bodies), distinct_declarations=len(declarations),
                retired=len(retired), core=core_inventory(base, archived_function_rows),
                libm=libm_inventory(base, archived_function_rows),
                darwin=darwin_inventory(base, archived_function_rows),
                detached=detached, compiler_replaced=len(original),
                stdio_replaced=len(proofs))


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
        for owner in ("bootstrap_spg_framing", "bootstrap_scalar_stdio", "bootstrap_rust_compiller"):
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
