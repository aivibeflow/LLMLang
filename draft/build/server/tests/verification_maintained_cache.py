"""Measure HTTP verification of reconstructed maintained publications in isolated stores."""
import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
from time import monotonic_ns

from mcp_e2e import TestSession, connect_http, scope
from mcp_test_daemon import daemon

CSTRING = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b"
FRAMING_PACKAGE_HITS = 52
PREVIOUS_HITS = 46
CATALOG = Path(__file__).resolve().parents[3] / "reports/implementation-073-075-live-named.json"


def digest(data):
    return sha256(json.dumps(data, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


@contextmanager
def session(binary, root, store, *, env=None):
    with daemon(binary, "--state-store", store, "--state-dir", root, env=env,
                startup_timeout=900, shutdown_timeout=180) as (url, token):
        with connect_http(url, token=token, timeout=1800) as connection:
            # This driver owns exactly one daemon child. Track server CPU
            # separately from wall time and from solver subprocesses.
            children = []
            for process in Path("/proc").glob("[0-9]*"):
                try:
                    fields = (process / "stat").read_text().rsplit(")", 1)[1].split()
                    if int(fields[1]) == os.getpid() and (process / "exe").resolve() == binary:
                        children.append(process / "stat")
                except (FileNotFoundError, ProcessLookupError, PermissionError):
                    continue
            stat, = children

            def cpu_ns():
                fields = stat.read_text().rsplit(")", 1)[1].split()
                return (int(fields[11]) + int(fields[12])) * 1_000_000_000 // os.sysconf("SC_CLK_TCK")

            yield TestSession(connection, root), cpu_ns


def comparable_queries(checks):
    """Compare unchanged checks across introduction of scoped history keys."""
    for check in checks:
        if check["kind"] == "checked_frame_layout" and check.get("history_query_digest"):
            assert check["certificate_evidence"]["wire_digest"] == "83d7d22cc4ed7a79967881189572066290b5b0575ccbf75b66965d9969245991"
            assert check["implementation_hash"] == "e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c"
            yield dict(check, history_query_digest=None)
        elif check.get("history_query_digest") == CSTRING:
            assert check["predicate"] == "owns_c_string(input)" and check["kind"] == "body_conformance"
            assert check["implementation_hash"] == "7b18c96da9b46d827de4ef40b31042a5843dae91f000d484b95583c597901c0b"
            assert check["rule_hash"] == "b9617a0f9b47dd38dbd6e1de8e4c2b7143ee31c401ca820c86aa1844d7a94640"
            yield dict(check, history_query_digest=None)
        else:
            yield check


def check_reuse(row, framing_certificates=0, *, cstring=True):
    stats = row["cache"]
    events = row["events"]
    assert stats["boogie_batches_started"] == events.get("solver/Boogie and Z3", [0])[0]
    assert stats["direct_z3_checks_started"] == events.get("solver/Z3", [0])[0]
    # Keep root-only coverage distinct from the two independently replayed
    # provider obligations reported in the linked workspace.
    linked = 2 + int(cstring) if framing_certificates == FRAMING_PACKAGE_HITS else 0
    # The current reader also checks the second owner of the same wire.
    scoped = int(bool(linked) and cstring)
    if framing_certificates and row["package"] == "bootstrap_spg_framing" and row["phase"] == "cold":
        runs = stats["verification_runs"]
        assert stats["direct_z3_checks_started"] == 52 - framing_certificates, row
        # Count the selected stdlib replays in lookups only.
        nested = 2 if framing_certificates == PREVIOUS_HITS else 17 + 2 * int(cstring)
        hits = framing_certificates + linked + nested
        assert runs["local_rows"] == 0, row
        assert runs["lookups"] == {"hits": hits + 2 * scoped, "misses": (71 + 3 * int(cstring) if linked else 68) - hits}, row
        assert runs["package_rows"] == runs["certificates_rechecked"] == framing_certificates + linked + scoped, row
        assert runs["package_solver_checks_avoided"] == framing_certificates + linked, row
    if row["phase"] in ("warm", "commit", "restart"):
        assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0, row
        if row["package"] == "bootstrap_spg_framing":
            runs = stats["verification_runs"]
            assert runs["solver_checks_avoided"] == 52 + linked, row
            assert runs["local_rows"] == 52 - framing_certificates, row
            assert runs["package_rows"] == runs["certificates_rechecked"] == framing_certificates + linked + scoped, row
            if row["phase"] == "restart":
                assert stats["generation_disk"]["hits"] > 0, row


COMPILER = "bootstrap_rust_compiller"


def wave6_sources(inventory):
    """Keep the historical profile separate from the six published Linux roots."""
    draft = CATALOG.parents[1]
    report = json.loads((CATALOG.parent / "implementation-073-075-integration-wave6.json").read_bytes())
    roots = report["inventory"]["unified"]
    fixture = json.loads(Path(__file__).with_name("fixtures").joinpath("compiler_publication.json").read_bytes())
    paths = {Path(path).name: draft / path for path in roots}
    assert len(paths) == len(roots) == 6
    for table, expected in fixture["tables"].items():
        assert sha256((paths[COMPILER] / (table + ".dump")).read_bytes()).hexdigest() == expected["dump"]
    pins = sorted(row["implementation"] for row in fixture["rows"].values())
    assert len(set(pins)) == len(pins) == 35
    assert fixture["version"] != inventory[COMPILER]["version"]
    inventory[COMPILER] = dict(
        version=fixture["version"], imports=fixture["imports"],
        rows=len(pins), selected=len(pins), bindings=digest(pins),
        # Raw inspect_spg functions projection for the four checked dumps.
        functions="482598e9974222db4beae5dddb15c16e29fc3aac4aaa1002b8e355232208ad55",
    )
    return paths, roots, fixture["rows"]


def run(binary, archives, work, names, store="sqlite", reapply=False, wave6=False,
        import_libm=False, catalog_only=False, previous_reader=False):
    work.mkdir(parents=True)
    journal = work / "timing"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    state = work / "state"
    inventory = json.loads(CATALOG.read_bytes())["packages"]
    image = sha256(binary.read_bytes()).hexdigest()
    loaded = set()
    if catalog_only:
        assert not (reapply or import_libm) and set(names) == inventory.keys()
    if import_libm:
        assert wave6 and set(names) == inventory.keys() - {"libm"}
    if wave6:
        paths, roots, compiler_rows = wave6_sources(inventory)
    else:
        paths = {}
    identities = {}
    sources = {}

    def record(name, phase, operation, arguments):
        journal.write_text("")
        cpu_start = cpu_ns()
        start = monotonic_ns()
        reply = client.call(operation, arguments)
        elapsed = monotonic_ns() - start
        cpu = cpu_ns() - cpu_start
        events = {}
        for line in journal.read_text().splitlines():
            event = json.loads(line)
            if event["category"] == "mcp":
                continue
            timing = events.setdefault(event["category"] + "/" + event["step"], [0, 0])
            timing[0] += event.get("count", 1)
            timing[1] += event["elapsed_ns"]
        row = dict(package=name, phase=phase, operation=operation, wall_ns=elapsed, cpu_ns=cpu,
                   events=events, server=image, store=store)
        if wave6 or catalog_only:
            row["archive_digest"] = sources[name]
            if name in identities:
                row["identity_digest"] = digest(identities[name])
        if operation == "apply_change_set":
            row["apply_digest"] = digest({k: reply[k] for k in (
                "revision", "identities", "affected_functions", "diagnostics")})
        if operation in ("verify_workspace", "commit_workspace"):
            row["cache"] = reply["cache_stats"]
            expected = PREVIOUS_HITS if previous_reader else FRAMING_PACKAGE_HITS
            check_reuse(row, expected if wave6 else 0)
        if operation == "verify_workspace":
            if wave6:
                checks = reply["report"]["report"].get("sequence_checks", [])
                row["sequence_digest"] = digest([{key: c.get(key) for key in (
                    "kind", "implementation_hash", "predicate", "rule_hash", "status",
                    "history_query_digest")} for c in comparable_queries(checks)])
                row["sequence_queries"] = [
                    dict(query=c["history_query_digest"], predicate=c.get("predicate", c["kind"]),
                         status=c["status"], solver=c["solver_check"],
                         reuse=c.get("verification_run_reuse"))
                    for c in checks if c.get("history_query_digest")]
            row["ok"] = reply["report"]["ok"]
            row["status"] = reply["report"]["report"]["status"]
            row["projection"] = digest(reply["publication_projection"])
            if "dependency_upgrade" in reply:
                gate = reply["dependency_upgrade"]
                row["dependency_digest"] = digest(gate)
                row["dependency_checks"] = len(gate["checks"])
        if operation in ("commit_workspace", "import_package"):
            row["version"] = reply["version_hash"]
            assert row["version"] == inventory[name]["version"]
            assert reply["imports"] == inventory[name]["imports"]
        with (work / "requests.jsonl").open("a") as stream:
            print(json.dumps(row, sort_keys=True), file=stream)
        print(name, phase, round(elapsed / 1e6), row.get("status"), flush=True)
        return reply

    def inspect(name):
        data = client.call("inspect_spg", {"package_name": name, "include_record_graph": True})
        expected = inventory[name]
        assert data["version_hash"] == expected["version"] and data["imports"] == expected["imports"]
        tables = data["tables"]
        assert len(tables["functions"]) == expected["rows"]
        functions = tables["functions"]
        if name in paths:
            root = roots[paths[name].relative_to(CATALOG.parents[1]).as_posix()]
            assert root == {"pins": digest(sorted(functions)), "rows": len(functions)}
        if wave6 and name == COMPILER:
            # Compare every selected compiler binding directly with the
            # independent current fixture, never the historical launcher.
            assert len(tables["bindings"]) == len(compiler_rows)
            for binding in tables["bindings"].values():
                interface = tables["interfaces"][binding["interfaceHash"]]
                pin = binding["implHash"]
                selected = compiler_rows[interface["name"].removeprefix(COMPILER + ".")]
                function = functions[pin]
                assert selected["implementation"] == function["implHash"] == pin
                assert selected["body"] == function["bodyHash"]
                assert selected["contract"] == function["providedContractHash"]
                assert selected["named"] == sha256(function["canonicalBody"].encode()).hexdigest()
        assert digest(functions) == expected["functions"], name
        pins = sorted({row["implHash"] for row in tables["bindings"].values()})
        assert len(pins) == expected["selected"] and digest(pins) == expected["bindings"], name

        identity = dict(version=data["version_hash"], imports=data["imports"], functions=digest(functions),
                        bindings=digest(pins), rows=len(functions), selected=len(pins))
        assert identities.setdefault(name, identity) == identity

    def load(name):
        if name in loaded:
            return
        for key in inventory[name]["imports"]:
            load(key.split(":")[0])
        path = paths.get(name, archives / name / "@unified")
        if wave6 or catalog_only:
            sources[name] = digest({f.name: sha256(f.read_bytes()).hexdigest()
                                    for f in path.iterdir() if f.suffix in (".dump", ".pb")})
        record(name, "import", "import_package", {"path": str(path)})
        inspect(name)
        loaded.add(name)

    def verify(name, phase, args):
        previous = -1
        for attempt in range(10):
            reply = record(name, phase if not attempt else f"{phase}-{attempt}", "verify_workspace", args)
            if reply["report"]["ok"]:
                return digest(reply["publication_projection"])
            report = reply["report"]["report"]
            checks = report.get("floating_checks", [])
            pending = [c for c in checks if c["status"] != "VERIFIED"]
            count = len(checks) - len(pending)
            assert phase == "cold" and report["status"] == "UNKNOWN" and pending and count > previous
            assert all(c["status"] == "UNKNOWN" and any(
                t in c.get("diagnostic", "") for t in ("deadline", "time limit")) for c in pending)
            previous = count
        raise AssertionError("floating verification did not complete")

    def open_args(name, phase):
        args = scope(record(name, phase, "open_workspace", {"package_name": name}))
        if name == "0001-hello-world":
            # The maintained entry requires its five process rules.
            args["run_process_cases"] = True
        return args

    def check_catalog():
        entries = client.call("inspect_spg", {})["packages"]
        assert len(entries) == len(inventory) == len(loaded)
        assert {e["name"]: (e["version_hash"], e["imports"]) for e in entries} == {
            name: (r["version"], r["imports"]) for name, r in inventory.items()}
        for name in sorted(loaded):
            inspect(name)

    projections = {}
    assert len(set(names)) == len(names)
    with session(binary, state, store) as (client, cpu_ns):
        for name in names:
            load(name)
            if catalog_only:
                continue
            args = open_args(name, "open")
            if reapply:
                operations = [{"op": "put_import", "type": "native_package",
                               "library": key.split(":")[0], "version": version}
                              for key, version in inventory[name]["imports"].items()
                              if key.endswith(":native_package")]
                assert operations, name
                edited = record(name, "apply", "apply_change_set", {
                    **args, "idempotency_key": "same-pins", "operations": operations,
                })
                assert edited["revision"] == args["expected_revision"] + 1
                args["expected_revision"] = edited["revision"]
            projections[name] = verify(name, "cold", args)
            assert verify(name, "warm", args) == projections[name]
            record(name, "commit", "commit_workspace", args)
            inspect(name)
    with session(binary, state, store) as (client, cpu_ns):
        if catalog_only:
            check_catalog()
        for name in projections:
            args = open_args(name, "reopen")
            assert verify(name, "restart", args) == projections[name]
            if wave6:
                inspect(name)
        if import_libm:
            # Add the independent numeric root only after timing restarts.
            # This exercises composition without a floating verifier retry.
            load("libm")
    if import_libm:
        with session(binary, state, store) as (client, cpu_ns):
            check_catalog()
    (work / "identities.json").write_text(json.dumps(identities, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("archives", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--store", choices=("file", "sqlite"), default="sqlite")
    parser.add_argument("--reapply", action="store_true", help="apply the existing native pins before verify")
    parser.add_argument("--wave6", action="store_true", help="use the six checked-in Linux publications")
    parser.add_argument("--import-libm", action="store_true",
                        help="after the other twelve Wave 6 roots, import libm and inspect all thirteen on restart")
    parser.add_argument("--catalog-only", action="store_true",
                        help="import all thirteen roots and compare them after restart without workspace verification")
    parser.add_argument("--previous-reader", action="store_true", help="compare the pre-grounding checker on the same publications")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    run(args.server.resolve(), args.archives.resolve(), args.work.resolve(), args.names, args.store,
        args.reapply, args.wave6, args.import_libm, args.catalog_only, args.previous_reader)
