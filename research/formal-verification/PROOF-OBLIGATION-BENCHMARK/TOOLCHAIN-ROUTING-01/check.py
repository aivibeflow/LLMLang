"""Replay two proof benchmark seed claims on the ordinary Toolchain gates."""
import argparse
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
from shutil import copyfile, which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "ab2087a6f6c99d8c67ec77f472aad56d7433a023"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SUITE = "draft/build/server/tests"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASES = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases"
SOURCE_FILES = (
    CAPTURE,
    f"{CASES}/POB-013.json",
    f"{CASES}/POB-024.json",
    "draft/adr/082-native-verification-ir-and-vcg.md",
    "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md",
    "draft/build/server/mcp_client.py",
    "draft/src/server/boogie_verify.rs",
    "draft/src/server/scalar_source.rs",
    "draft/src/server/verification_runs.rs",
    f"{SUITE}/mcp_e2e.py",
    f"{SUITE}/c_import_target.py",
    f"{SUITE}/mcp_test_daemon.py",
)
BODIES = ("range", "explicit", "empty_accept", "dropped_upper", "loop_unsupported")
REFERENCES = {"admit": ("POB-013", "range"), "translate": ("POB-024", "explicit")}
CHANGES = (
    ("empty_accept", "admit", "REJECTED"),
    ("dropped_upper", "translate", "REJECTED"),
    ("foreign_unsupported", "translate", "UNSUPPORTED"),
)
SIGNATURE = "(n: I64) -> I64"


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def expected_tables(plan):
    """Derive rows by set membership, independently of source AST or prover."""
    tables = {}
    for case, profile in plan["cases"].items():
        domain = profile["domain"]
        reference = {point: int(point in profile["accept"]) for point in domain}
        mutant = {point: int(point in profile["mutant_accept"]) for point in domain}
        tables[case] = {
            "reference": [[point, reference[point]] for point in domain],
            "mutant": [[point, mutant[point]] for point in domain],
            "different": [point for point in domain if reference[point] != mutant[point]],
            "explicit_witness": profile["witness"],
        }
    require(dict(tables["POB-013"]["reference"])[0] == 1, "positive witness must admit zero")
    require(3 in tables["POB-024"]["different"], "upper-clause witness must separate the mutant")
    return tables


def compact_report(report, names):
    """Resolve procedure and unsupported rows to the actual authored identity."""
    checks = {}
    for row in report.get("checks", []):
        mapped = report["identities"][row["function"]]["implementation_hash"]
        require(mapped in names, f"unexpected verification subject {mapped}")
        checks[names[mapped]] = {key: row[key] for key in (
            "body", "refinement", "body_procedure", "refinement_procedure", "domains", "body_counterexamples"
        ) if key in row}
    unsupported = report.get("unsupported", [])
    return {"status": report["status"], "scalar_status": report.get("scalar_status"),
            "boogie_source_sha256": report.get("boogie_source_sha256"),
            "checks": checks, "unsupported": unsupported}


def archived_runs(client, edited, verification):
    from mcp_e2e import read_object

    root = f"llmlang://workspace/{edited['workspace_id']}/object"
    records = []
    for identity in verification["run_ids"]:
        run = read_object(client, f"{root}/verification_runs/{identity}")["row"]
        row = read_object(client, f"{root}/verification_obligations/{run['obligation_hash']}")["row"]
        records.append({
            "status": run["status"],
            "obligation_hash": run["obligation_hash"],
            "toolchain_digest": run["toolchain_digest"],
            "obligation": row,
        })
    return sorted(records, key=lambda item: item["obligation_hash"])


def author(client, bodies, tables):
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob_routing", "language_version": "2.5.8.1.1"})
    sample = tables["POB-013"]["reference"]
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "truth_table", "rules": [
            {"kind": "requires", "predicate": f"{sample[0][0]} <= n <= {sample[-1][0]}"},
            {"kind": "ensures", "predicate":
             "((n == 0 or n == 1 or n == 2) and result == 1) or "
             "((n < 0 or n > 2) and result == 0)"},
        ]},
    ]
    for name, (_, body) in REFERENCES.items():
        operations.extend([
            {"op": "put_function", "id": name, "signature": SIGNATURE,
             "canonical_body": bodies[body], "provided_contract": local("truth_table")},
            {"op": "put_interface", "id": f"{name}_interface", "name": name, "public_contract": local("truth_table")},
            {"op": "bind", "interface": local(f"{name}_interface"), "implementation": local(name),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(f"{name}_interface"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_pob_{name}"}},
        ])
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "baseline", operations))


def edit(client, snapshot, ids, body, changed, label, version, *, succeeds=True):
    from mcp_e2e import apply_request, local

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    operations = [
        {"op": "set_version", "version": version, "expected_version": "1"},
        {"op": "put_function", "id": label, "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": ids["truth_table"]},
        {"op": "bind", "interface": ids[f"{changed}_interface"], "implementation": local(label),
         "expected_implementation": ids[changed]},
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        label, operations), succeeds=succeeds)


def add_foreign_provider(client, snapshot, archive):
    """Attach an ordinary C provider only to a plain local interface."""
    from c_import_target import declaration
    from mcp_e2e import apply_request, local

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    foreign = declaration("foreign_provider", "fixture_range", archive)
    foreign.update(signature=SIGNATURE, provided_contract=local("foreign_plain"))
    foreign["c_import"]["signature"] = {"parameters": ["ssize_t"], "result": "ssize_t"}
    operations = [
        {"op": "set_version", "version": "4", "expected_version": "1"},
        {"op": "put_contract", "id": "foreign_plain", "rules": []},
        foreign,
        {"op": "put_interface", "id": "opaque", "name": "opaque", "public_contract": local("foreign_plain")},
        {"op": "bind", "interface": local("opaque"), "implementation": local("foreign_provider"),
         "arch": "x86_64", "os": "linux", "expected_implementation": None},
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        "foreign_partial", operations))


def claim_foreign_provider(client, snapshot, interface, provider):
    """Require a new public refinement on the same previously assumed provider."""
    from mcp_e2e import apply_request

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    operations = [
        {"op": "set_version", "version": "5", "expected_version": "4"},
        {"op": "bind", "interface": interface, "implementation": provider,
         "arch": "x86_64", "os": "linux", "expected_implementation": None},
    ]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        "foreign_unsupported", operations))


def foreign_truth_table(scratch, tables):
    """Check the provider implementation directly, outside Toolchain evidence admission."""
    from c_import_target import make_archive

    source = HERE / "foreign.c"
    archive = make_archive(scratch, "pob_foreign_guard", source.read_text(), "-O2")
    shared = scratch / "pob_foreign_oracle.so"
    subprocess.run(["cc", "-shared", "-o", shared, "-Wl,--whole-archive", archive, "-Wl,--no-whole-archive"],
                   check=True, timeout=15)
    function = ctypes.CDLL(str(shared)).fixture_range
    function.argtypes = [ctypes.c_ssize_t]
    function.restype = ctypes.c_ssize_t
    expected = tables["POB-024"]["reference"]
    actual = [[point, function(point)] for point, _ in expected]
    require(actual == expected, "foreign C provider differs from independent finite truth table")
    return archive, {"source_sha256": digest(source), "archive_sha256": digest(archive), "observations": actual}


def native_table(client, snapshot, tables):
    request = {"snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": True}
    artifact = Path(client.call("build_package", request)["artifact"])
    library = ctypes.CDLL(str(artifact))
    observations = {}
    for name, (case, _) in REFERENCES.items():
        function = getattr(library, f"llmlang_c_pob_{name}")
        function.argtypes = [ctypes.c_int64]
        function.restype = ctypes.c_int64
        observed = [[point, function(point)] for point, _ in tables[case]["reference"]]
        require(observed == tables[case]["reference"], f"{case}: observed truth table changed")
        observations[case] = observed
    return {"snapshot": snapshot, "artifact_sha256": digest(artifact), "truth_tables": observations}


def run(client, scratch, capture, bodies, tables):
    from mcp_e2e import read_object, scope

    def read_body(edited, implementation, template):
        uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{implementation}"
        stored = read_object(client, uri)
        require("".join(stored["row"]["canonical_body"].split()) == "".join(template.split()),
                "stored body differs from authoring template")
        return stored["content_hash"]

    def capture_report(label, report):
        actual = report["boogie_source_sha256"]
        saved = scratch / f"{actual}.bpl"
        require(isinstance(actual, str) and saved.exists() and digest(saved) == actual,
                f"{label}: missing exact Boogie input capture")
        for check in report["checks"].values():
            for field in ("body_procedure", "refinement_procedure"):
                if check.get(field):
                    require(f"procedure {check[field]}(" in saved.read_text(),
                            f"{label}: reported proof role absent from Boogie input")
        if capture is not None:
            copyfile(saved, capture / f"{label}.bpl")

    baseline = author(client, bodies, tables)
    ids = baseline["identities"]
    baseline_subjects = {ids[name]: name for name in REFERENCES}
    initial = client.call("verify_workspace", scope(baseline))
    initial_report = compact_report(initial["report"]["report"], baseline_subjects)
    require(initial["report"]["ok"] and initial_report["status"] == "VERIFIED", f"baseline: {initial}")
    require(set(initial_report["checks"]) == set(REFERENCES), "baseline verification omitted a subject")
    for check in initial_report["checks"].values():
        require(check["body"] == check["refinement"] == "verified", f"baseline: {check}")
        require(check["domains"]["provided"]["status"] == check["domains"]["public"]["status"] == "inhabited",
                "baseline proof is vacuous")
    capture_report("reference", initial_report)
    initial_runs = archived_runs(client, baseline, initial)
    require(len(initial_runs) == 4 and all(row["status"] == "VERIFIED" for row in initial_runs),
            f"baseline runs: {initial_runs}")
    require({row["obligation"]["kind"] for row in initial_runs} == {"body_conformance", "public_refinement"},
            f"baseline proof roles: {initial_runs}")
    initial_hashes = {name: read_body(baseline, ids[name], bodies[template])
                      for name, (_, template) in REFERENCES.items()}
    published = client.call("commit_workspace", scope(baseline))
    restored = client.call("import_package", {"path": published["package_path"]})
    require(restored["snapshot_id"] == published["snapshot_id"], "initial publication identity changed on import")

    loop = edit(client, published["snapshot_id"], ids, bodies["loop_unsupported"], "translate",
                "loop_unsupported", "6", succeeds=False)
    require(loop["code"] == "ValidationFailed" and "expected a plain immutable local name" in loop["message"],
            f"unexpected initial loop authoring disposition: {loop}")
    archive, foreign_oracle = foreign_truth_table(scratch, tables)
    plain = add_foreign_provider(client, published["snapshot_id"], archive)
    provider = plain["identities"]["foreign_provider"]
    checked_plain = client.call("verify_workspace", scope(plain))
    partial = compact_report(checked_plain["report"]["report"], baseline_subjects)
    require(checked_plain["report"]["ok"] and partial["status"] == "PARTIALLY_VERIFIED" and
            all(partial["checks"][name]["body"] == "verified" for name in REFERENCES),
            f"plain foreign provider: {checked_plain}")
    capture_report("foreign_partial", partial)
    partial_attempts = archived_runs(client, plain, checked_plain)
    require(any(attempt["status"] == "ASSUMED" and attempt["obligation"]["kind"] == "body_conformance" and
                attempt["obligation"].get("caller_impl_hash") == provider for attempt in partial_attempts),
            f"missing non-proof assumption on the exact foreign implementation: {partial_attempts}")
    partial_publication = client.call("commit_workspace", scope(plain))
    require(partial_publication["snapshot_id"] != published["snapshot_id"], "partial snapshot identity reused")
    revisions = {}
    for version, (label, changed, status) in enumerate(CHANGES, 2):
        unsupported_path = status == "UNSUPPORTED"
        if unsupported_path:
            edited = claim_foreign_provider(client, partial_publication["snapshot_id"],
                                            ids["translate_interface"], provider)
            current = provider
            failed_version = "5"
        else:
            edited = edit(client, published["snapshot_id"], ids, bodies[label], changed, label, str(version))
            current = edited["identities"][label]
            failed_version = str(version)
        prior = ids[changed]
        require(current != prior, f"{label}: body change did not change implementation identity")
        sibling = "translate" if changed == "admit" else "admit"
        current_subjects = {current: changed, ids[sibling]: sibling, prior: f"prior_{changed}"}
        preview = client.call("verify_workspace", scope(edited))
        report = compact_report(preview["report"]["report"], current_subjects)
        require(not preview["report"]["ok"] and report["status"] == status, f"{label}: {preview}")
        require(report["checks"].get(sibling, {}).get("body") == "verified", f"{label}: sibling proof absent")
        capture_report(label, report)
        if status == "REJECTED":
            case = REFERENCES[changed][0]
            check = report["checks"][changed]
            witnesses = [row for row in check["body_counterexamples"] if row["status"] == "confirmed-source"]
            require(witnesses, f"{label}: missing independent source witness")
            for witness in witnesses:
                point = witness["arguments"]["n"]
                observed = witness["observed_outcome"]
                require(point in tables[case]["different"] and observed["value"] == dict(tables[case]["mutant"])[point],
                        f"{label}: reported witness disagrees with set oracle: {witness}")
        else:
            require(changed not in report["checks"] and any(
                row.get("implementation_hash") == current and row["kind"] == "public_refinement"
                for row in report["unsupported"]), f"{label}: missing exact unsupported public refinement: {report}")
        refused = client.call("commit_workspace", scope(edited), succeeds=False)
        require(refused["code"] == "VerificationFailed" and
                refused["verification"]["report"]["report"]["status"] == status and "snapshot_id" not in refused,
                f"{label}: unsupported/mutant revision was admitted")
        package_directory = Path(published["package_path"]).parent
        require(not (package_directory / failed_version).exists(), f"{label}: refused version has package bytes")
        workspace = client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]})
        require(workspace["state"] == "open", f"{label}: refusal closed workspace")
        attempts = archived_runs(client, edited, preview)
        require(not any(row["status"] == "VERIFIED" and row["obligation"]["kind"] == "body_conformance" and
                        row["obligation"].get("caller_impl_hash") == current for row in attempts),
                f"{label}: unexpected verified current implementation attempt")
        if unsupported_path:
            refused_refinements = [row for row in attempts if row["obligation"]["kind"] == "public_refinement" and
                                   row["obligation"].get("caller_impl_hash") == current]
            require([row["status"] for row in refused_refinements] == ["UNSUPPORTED"],
                    f"exact target refinement attempts: {refused_refinements}")
        recorded_hash = (foreign_oracle["source_sha256"] if unsupported_path else
                         read_body(edited, current, bodies[label]))
        revisions[label] = {"report": report, "commit": refused["code"], "workspace_state": workspace["state"],
                            "replacement_impl": current, "prior_impl": prior, "unchanged_impl": ids[sibling],
                            "replacement_source_hash": recorded_hash, "attempts": attempts}
    return {"reference": {"report": initial_report, "attempts": initial_runs, "body_hashes": initial_hashes,
                          "subjects": baseline_subjects, "reimport": restored["verification_status"],
                          "native": native_table(client, published["snapshot_id"], tables)}, "revisions": revisions,
            "first_authoring_refusal": loop, "foreign_oracle": foreign_oracle,
            "foreign_partial": {"report": partial, "impl_hash": provider, "snapshot": partial_publication["snapshot_id"],
                              "attempts": partial_attempts}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    require(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *SOURCE_FILES]),
            "tracked source inputs differ")
    build_inputs = ("draft/src/server", "draft/src/library",
                    "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    require(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build_inputs]),
        "prepared server or checked build inputs differ")
    plan = json.loads((HERE / "preregister.json").read_bytes())
    tables = expected_tables(plan)
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"] for name in BODIES}
    if args.captured is not None:
        args.captured.mkdir()
    tools = {key: Path(os.environ[key]).resolve(strict=True) for key in ("BOOGIE", "Z3")}
    tools.update(server=args.server, cc=Path(which("cc")), ar=Path(which("ar")),
                 rustc=Path(which("rustc")), dotnet=Path(os.environ["DOTNET_ROOT"]) / "dotnet")
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    try:
        with TemporaryDirectory(prefix="llmlang-pob-routes-") as directory:
            scratch = Path(directory)
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools["BOOGIE"]),
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, scratch / "catalog") as client:
                    result = run(client, scratch, args.captured, bodies, tables)
            sampled_bytes = sum(path.stat().st_size for path in scratch.rglob("*") if path.is_file())
    finally:
        shutdown_suite_daemons()
    print(json.dumps({
        "baseline": BASELINE, "prepared_server_source": SERVER_SOURCE,
        "python": platform.python_version(), "host": platform.uname()._asdict(),
        "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
        "tool_sha256": {name: digest(path) for name, path in tools.items()},
        "source_sha256": {name: digest(root / name) for name in SOURCE_FILES},
        "oracle": tables, "sampled_scratch_bytes": sampled_bytes, **result,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
