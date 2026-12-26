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

CATALOG = Path(__file__).resolve().parents[3] / "reports/implementation-073-075-live-named.json"


def digest(data):
    return sha256(json.dumps(data, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


@contextmanager
def session(binary, root, store):
    with daemon(binary, "--state-store", store, "--state-dir", root,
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


def check_reuse(row):
    stats = row["cache"]
    events = row["events"]
    assert stats["boogie_batches_started"] == events.get("solver/Boogie and Z3", [0])[0]
    assert stats["direct_z3_checks_started"] == events.get("solver/Z3", [0])[0]
    if row["phase"] in ("warm", "commit", "restart"):
        assert stats["direct_z3_checks_started"] == stats["boogie_batches_started"] == 0, row
        if row["package"] == "bootstrap_spg_framing":
            runs = stats["verification_runs"]
            assert runs["local_rows"] == runs["solver_checks_avoided"] == 52, row
            assert runs["package_rows"] == runs["certificates_rechecked"] == 0, row
            if row["phase"] == "restart":
                assert stats["generation_disk"]["hits"] > 0, row


def run(binary, archives, work, names, store="sqlite", reapply=False):
    work.mkdir(parents=True)
    journal = work / "timing"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    state = work / "state"
    inventory = json.loads(CATALOG.read_bytes())["packages"]
    image = sha256(binary.read_bytes()).hexdigest()
    loaded = set()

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
        if operation == "apply_change_set":
            row["apply_digest"] = digest({k: reply[k] for k in (
                "revision", "identities", "affected_functions", "diagnostics")})
        if operation in ("verify_workspace", "commit_workspace"):
            row["cache"] = reply["cache_stats"]
            check_reuse(row)
        if operation == "verify_workspace":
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
        assert digest(tables["functions"]) == expected["functions"], name
        pins = sorted({row["implHash"] for row in tables["bindings"].values()})
        assert len(pins) == expected["selected"] and digest(pins) == expected["bindings"], name

    def load(name):
        if name in loaded:
            return
        for key in inventory[name]["imports"]:
            load(key.split(":")[0])
        path = archives / name / "@unified"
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

    projections = {}
    with session(binary, state, store) as (client, cpu_ns):
        for name in names:
            load(name)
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
        for name in names:
            args = open_args(name, "reopen")
            assert verify(name, "restart", args) == projections[name]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("archives", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("names", nargs="+")
    parser.add_argument("--store", choices=("file", "sqlite"), default="sqlite")
    parser.add_argument("--reapply", action="store_true", help="apply the existing native pins before verify")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    run(args.server.resolve(), args.archives.resolve(), args.work.resolve(), args.names, args.store, args.reapply)
