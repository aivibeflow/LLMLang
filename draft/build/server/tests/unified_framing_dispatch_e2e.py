"""Assemble the dispatch graph in dependency order and check the rebuilt helpers via MCP."""

import argparse
from contextlib import contextmanager
import json
import re
from pathlib import Path
from tempfile import TemporaryDirectory

from byte_record_sources import PINS as RECORDS, active
import framing_refusals as proof
from framing_dispatch_graph import COMMAND, DIRECT, LAUNCH, PACKAGE, inventory, selected
from framing_dispatch_sources import PINS, prepare
from framing_dispatch_witness import archive, witness
from framing_dispatch_roots import bundle_cases, execute, stage
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_file_buffer_e2e import EMPTY, OLD_OPTIONS, READ, WRITE, check_bindings, retain_open
from unified_first_block_e2e import package_tables
from unified_framing_vector_e2e import (
    BUILD, FRAMING, PLAIN, apply, create, digest, function, clean_git_package, public_function,
    publish, verify,
)
from unified_record_program_e2e import linux_providers

PORTABLE = {"a80b", "b137", "1d23", "9923", "39f1"}
ROOTS = {COMMAND, LAUNCH}


def inputs(key, pins, options):
    if key in RECORDS:
        original, sig, body = active(key, {k: v for k, v in pins.items() if k in RECORDS})
    else:
        original, sig, body = prepare(key, pins)
    assert original["providedContractHash"] == EMPTY
    assert {p for p, _ in DIRECT.findall(body)} == {pins[p[:4]] for p, _ in DIRECT.findall(original["canonicalBody"])}
    assert all(rule == EMPTY for _, rule in DIRECT.findall(body))
    if key == "4ed2":
        body = body.replace("let wire_mode =", "let wire_mode: U8 =")
    return sig, body.replace(OLD_OPTIONS, options)


def name(key):
    if PINS[key] in (READ, WRITE):
        return "read_file" if PINS[key] == READ else "write_bytes"
    return "helper_" + key


def vector_proofs(result, report):
    # Generic instantiations have a separate proof per substitution site.
    # They must not be confused with monomorphic call_compatibility rows.
    checked = set()
    sites = set()
    for item in result["dependency_upgrade"]["checks"]:
        if item["caller_impl_hash"] not in report["active_pins"].values():
            continue
        name = item["qualified_interface"]
        provider = report["active_providers"][name]
        assert item["status"] == "VERIFIED" and item["caller_package"] == FRAMING
        assert item["package_slot"] == "stdlib" and item["candidate_version"] == provider["versionHash"]
        assert item["candidate_function_signature_hash"] == provider["functionSignatureHash"]
        assert item["target"] == {"arch": "x86_64", "os": "linux"}
        assert item["impl_hash"] == provider["implHash"]
        assert item["required_interface_hash"] == provider["interfaceHash"]
        assert item["candidate_interface_hash"] == provider["interfaceHash"]
        assert item["function_signature_hash"] == provider["functionSignatureHash"]
        assert item["required_contract_hash"] == provider["requiredContractHash"]
        assert item["candidate_contract_hash"] == provider["providedContractHash"]
        site = (item["caller_impl_hash"], item["call_site"], item["impl_hash"])
        assert site not in sites
        sites.add(site)
        if name.startswith("stdlib.io."):
            continue
        assert item["refinement_proof"] == "identical_sequence_contract"
        proofs = item["implementation_proof"]["checks"]
        assert len(proofs) == 2 and {proof["kind"] for proof in proofs} == {
            "body_conformance", "public_refinement",
        }
        for proof in proofs:
            assert proof["status"] == "VERIFIED" and proof["implementation_hash"] == item["impl_hash"]
            assert proof["contract_hash"] == item["required_contract_hash"]
        caller = item["caller_impl_hash"]
        checked.add((caller, item["impl_hash"], item["required_contract_hash"]))
    report["vector_proofs"] = sorted(checked)
    report["package_sites"] = sorted(sites)


def check_sites(node, path, providers):
    if isinstance(node, list):
        for index, child in enumerate(node):
            yield from check_sites(child, path + "/" + str(index), providers)
    elif isinstance(node, dict):
        if node.get("kind") == "package_call":
            ref = node["reference"]
            provider = providers[ref["qualified_interface"]]
            assert ref["package_slot"] == "stdlib"
            assert ref["required_interface_hash"] == provider["interfaceHash"]
            assert ref["function_signature_hash"] == provider["functionSignatureHash"]
            assert ref["required_contract_hash"] == provider["requiredContractHash"]
            if "implementation" in node:
                assert node["implementation"] == provider["implHash"]
            yield path, provider["implHash"]
        for key, child in node.items():
            yield from check_sites(child, path + "/" + key, providers)


def check_edges(tables, report):
    providers = report["active_providers"]
    required = set()
    vectors = set()
    sites = set()
    for pin, row in tables["functions"].items():
        sites.update((pin, path, impl) for path, impl in check_sites(row["semanticBody"], "/canonical_body", providers))
        text = row["canonicalBody"]
        required.update((pin, target, contract) for target, contract in DIRECT.findall(text))
        for path in PACKAGE.findall(text):
            provider = providers[re.sub(r"\s*::\s*", ".", path)]
            edges = required if provider["name"].startswith("stdlib.io.") else vectors
            edges.add((pin, provider["implHash"], provider["requiredContractHash"]))
    resolved = {(r["callerImplHash"], r["calleeImplHash"], r["callerRequiredContractHash"])
                for r in tables["verification_obligations"].values() if r["kind"] == "call_compatibility"}
    assert required == resolved, required ^ resolved
    roots = "2285" in report["active_pins"]
    assert len(sites) == (109 if roots else 101) and sorted(sites) == report["package_sites"]
    assert sorted(vectors) == report["vector_proofs"]
    assert (len(resolved), len(vectors)) == ((147, 86) if roots else (111, 83))
    if roots:
        pins = report["active_pins"]
        local = set(pins.values())
        graph = {caller: {callee for src, callee, _ in resolved if src == caller and callee in local}
                 for caller in local}
        report["active_closures"] = {}
        for root, count in ((COMMAND, 24), (LAUNCH, 7)):
            active = pins[root[:4]]
            assert len(graph[active]) == count
            reached, pending = set(), [active]
            while pending:
                new = graph[pending.pop()] - reached
                reached.update(new)
                pending.extend(new)
            assert reached == {pins[pin[:4]] for pin in report["closures"][root]}
            report["active_closures"][active] = sorted(reached)
    if "verified_calls" in report:
        targets = {r["implementation"] for r in report["verified_contracts"].values()}
        assert report["verified_calls"] == sorted(edge for edge in resolved if edge[1] in targets)
    report["active_edges"] = sorted(resolved)
    print("resolved", len(resolved), "call obligations and", len(vectors), "vector dependencies", flush=True)


def author(client, catalog, report, expected, *, executable=True, refusals=False, semantic_errors=False):
    base, requirements, selected_vectors = linux_providers(client, catalog)
    workspace = apply(client, create(client, FRAMING), "provider", requirements)
    tables = package_tables(client, "stdlib")
    workspace, options = retain_open(client, workspace, tables)
    report["active_providers"] = {
        n: selected({k: list(tables[k].values()) for k in ("functions", "interfaces", "bindings")}, n, base[-1]["version_hash"])
        for n in report["providers"]
    }
    pending = [p[:4] for p in report["order"] if p not in ROOTS]
    remaining = {key: {r["calleeImplHash"][:4] for r in report["edges"]
                       if r["callerImplHash"] == PINS[key] and r["calleeImplHash"] in report["functions"]}
                 for key in pending}
    pins = {}
    provided = {}
    if refusals:
        workspace = apply(client, workspace, "contracts", proof.contracts())
        provided = {k: workspace["identities"]["rule_" + k] for k in proof.RULES}

    def source(key, active, options):
        sig, body = inputs(key, active, options)
        if refusals:
            body = proof.repin(DIRECT, proof.guarded(key, body), active, provided)
        return sig, body

    while pending:
        available = dict(pins)
        changes = [PLAIN]
        batch = []
        for key in pending:
            if not remaining[key] <= available.keys():
                continue
            sig, body = source(key, available, options)
            label = name(key)
            ops = public_function(FRAMING, label, sig, body) if key in PORTABLE else function(label, sig, body)
            # A literal implementation pin is not a local ID dependency.
            # Give same-batch callees earlier local IDs in the ready queue.
            local_id = f"row_{len(batch):03d}"
            ops[0]["id"] = ops[2]["implementation"]["local"] = local_id
            if key in provided:
                ops[0]["provided_contract"] = ops[1]["public_contract"] = provided[key]
            changes.extend(ops)
            batch.append((key, local_id))
            if key in expected:
                available[key] = expected[key]
        assert batch
        print("staging", [key for key, _ in batch], flush=True)
        workspace = apply(client, workspace, "dispatch-" + batch[0][0], changes)
        for key, local_id in batch:
            pin = workspace["identities"][local_id]
            if key in expected:
                assert pin == expected[key], key
            pins[key] = pin
            pending.remove(key)
            print("OK", key, pin, flush=True)
        if any(key == "9e61" for key, _ in batch):
            sig, body = source("9e61", pins, options)
            for label, decl, mutant in (
                ("stale", sig, body.replace(pins["9923"], PINS["9923"])),
                ("callee", sig, body.replace(pins["9923"], pins["a80b"])),
                ("shared", sig.replace('"&mut [U8]"', 'ByteSlice'), body),
            ):
                assert (decl, mutant) != (sig, body)
                err = apply(client, workspace, "reject-" + label,
                            [PLAIN, *function("bad", decl, mutant)], succeeds=False)
                assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
    assert len(pins) == 53
    if executable:
        workspace = stage(client, workspace, pins, options, report, source, expected, provided)
    if semantic_errors:
        assert refusals and executable
        return proof.semantic_errors(client, workspace, pins, options, provided)
    print("verifying", len(pins), flush=True)
    report["active_pins"] = pins
    result = verify(client, workspace)
    checks = result["report"]["report"]
    assert not result["failures"] and checks["file_cleanup_native_source"] == "CHECKED"
    assert checks["file_buffer_native_source"] == "CHECKED_CONDITIONAL"
    assert set(checks["no_behavioral_obligations"]) == {
        pin for key, pin in pins.items() if key not in provided and PINS[key] not in (READ, WRITE, COMMAND, LAUNCH)
    }
    report["workspace_status"] = checks["status"]
    report["no_behavioral_obligations"] = sorted(checks["no_behavioral_obligations"])
    if refusals:
        proof.check_proofs(checks, report, provided)
    vector_proofs(result, report)
    framing = publish(client, workspace)
    assert framing["version_hash"] == result["publication_projection"]["version_hash"]
    print("published", framing["version_hash"], flush=True)
    tables = package_tables(client, FRAMING)
    records = tables["functions"]
    check_edges(tables, report)
    assert set(records) == set(pins.values())
    report["active_bodies"] = {}
    for key, pin in pins.items():
        row = records[pin]
        assert row["providedContractHash"] == provided.get(key, EMPTY) and row["canonicalTextVersion"] == 1
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        spec = dict(body_hash=row["bodyHash"], function_signature_hash=row["functionSignatureHash"],
                    provided_contract_hash=provided.get(key, EMPTY))
        if key not in PORTABLE:
            spec.update(arch="x86_64", os="linux")
        assert pin == digest("llmlang-implementation/v2", spec)
        signature, text = source(key, pins, options)
        declaration = tables["function_signatures"][row["functionSignatureHash"]]
        assert declaration["functionSignatureContent"] == signature, key
        assert (row["arch"], row["os"]) == (("", "") if key in PORTABLE else ("x86_64", "linux"))
        assert set(DIRECT.findall(row["canonicalBody"])) == set(DIRECT.findall(text)), key
        if key in ("4ed2", "2285") or row["semanticBody"]["body"].get("program", {}).get("record"):
            pattern = r"\blet\s+(?:mut\s+)?(\w+)"
            assert re.findall(pattern, text) == re.findall(pattern, row["canonicalBody"]), key
        report["active_bodies"][key] = spec
    built = client.call("build_package", {**BUILD, "optimize": False, "package_name": FRAMING,
                                         "expected_version_hash": framing["version_hash"]})
    receipt = built["build_inputs"]
    check_bindings(client, receipt)
    assert set(selected_vectors.values()) <= {r["impl_hash"] for r in receipt["bindings"]}
    report.update(version=framing["version_hash"], generated_source=receipt["generated_source_sha256"])
    print("compiled", report["generated_source"], flush=True)
    return (*base, framing), tables, receipt


@contextmanager
def graph_session(server, state, store):
    with daemon(server, "--state-store", store, "--state-dir", state, startup_timeout=300, shutdown_timeout=180) as (url, token):
        with connect_http(url, token=token, timeout=900) as connected:
            yield TestSession(connected, state)


def exercise(server, catalog, stage0, work, output, expected=None, *, executable=True, bundle=None, refusals=False, export=None):
    report = inventory()
    if refusals:
        from framing_contract_pins import PINS as edition

        if expected:
            assert all(edition[k] == v for k, v in expected.items())
        expected = edition
        assert executable
        with graph_session(server, work / "invalid", "file") as client:
            report["mutation_commit"] = proof.countermodels(client, inputs("55e7", {}, ""), inputs("51a0", {}, ""))
    historical = archive(stage0, work)
    with graph_session(server, work / "author", "file") as client:
        packages, tables, receipt = author(client, catalog, report, expected or {}, executable=executable, refusals=refusals)
        checkouts = [(p, clean_git_package(work / p["package_name"], p)) for p in packages]
    with graph_session(server, work / "cold", "sqlite") as client:
        for package, path in checkouts:
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == package["version_hash"]
        recovered = package_tables(client, FRAMING)
        assert recovered["functions"] == tables["functions"]
        assert recovered["function_signatures"] == tables["function_signatures"]
        assert recovered["verification_obligations"] == tables["verification_obligations"]
        check_edges(recovered, report)
        built = client.call("build_package", {**BUILD, "package_name": FRAMING, "optimize": False,
                                             "expected_build_inputs": receipt})
        assert built["build_inputs"] == receipt
        report["cold_build_status"] = built["verification_status"]
        if executable:
            report["stage0_cases"] = execute(work, built["artifact"])
            if bundle:
                report["bundle_cases"] = bundle_cases(work / "stage0-reference", built["artifact"], bundle)
                if refusals:
                    report["bundle_faults"] = proof.bundle_faults(
                        work / "stage0-reference", built["artifact"], work / "historical-catalog",
                    )
        else:
            witness(work, built, historical)
        print("recovered and executed", report["version"], flush=True)
    if export:
        import shutil
        export.mkdir()
        for publication, path in checkouts:
            shutil.copytree(path, export / publication["package_name"])
    if output:
        output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("--export", type=Path, help="Save the four validated archives in a new directory")
    parser.add_argument("--prior", type=Path, help="Batch callers using a previous report and recheck every supplied pin")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--bundle", type=Path, help="Pinned v3 historical stage0 catalog and package directories")
    parser.add_argument("--refusals", action="store_true", help="Verify the 53 active framing contracts and mutation controls")
    parser.add_argument("--helpers-only", action="store_true", help="Run the independent 53-export library witness")
    parser.add_argument("--semantic-errors", action="store_true",
                        help="Stage a disposable contracted edition and check 33 semantic errors")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        if args.semantic_errors:
            from framing_contract_pins import PINS as edition

            with graph_session(args.server.resolve(strict=True), Path(tmp) / "mutants", "file") as client:
                evidence = author(client, args.catalog.resolve(strict=True), inventory(), edition,
                                  refusals=True, semantic_errors=True)
                print(json.dumps(evidence, sort_keys=True))
                if args.output:
                    args.output.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
            raise SystemExit
        exercise(args.server.resolve(strict=True), args.catalog.resolve(strict=True),
                 args.stage0.resolve(strict=True), Path(tmp), args.output,
                 json.loads(args.prior.read_bytes())["active_pins"] if args.prior else None,
                 executable=not args.helpers_only, bundle=args.bundle, refusals=args.refusals, export=args.export)
