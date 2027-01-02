"""Replay two ordinary Toolchain cases through the movable-task ABI."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
from shutil import which
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "e21fd5b8690515908a767a659b11231f942bf879"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
EVENTS = {
    1: "acquire", 2: "debit", 3: "destination", 4: "request_cancel", 5: "proceed",
    6: "credit", 7: "fail_cleanup", 8: "drop_empty", 9: "drop_live",
    10: "take_cancelled", 11: "take_completed",
}
SOURCES = (
    "draft/build/server/atomic_builtins.py",
    "draft/build/server/mcp_client.py",
    f"{TESTS}/mcp_e2e.py",
    f"{TESTS}/mcp_test_daemon.py",
    f"{TESTS}/associated_operations_target.py",
    f"{TESTS}/c_import_target.py",
    f"{TESTS}/stackless_handoff_target.py",
)
BODIES = ("event", "dispose", "worker", "run_case", "main")


def hash_file(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def expected_case(cancel):
    """Derive the trace with balances and lease count without reading native hook data."""
    initial = (10, 3)
    amount = 2
    gate_balance = [initial[0] - amount, initial[1]]
    return {
        "trace": ["acquire", "debit", "destination",
                  *(["request_cancel"] if cancel else ["proceed", "credit"]),
                  "fail_cleanup", "drop_empty", "take_cancelled" if cancel else "take_completed"],
        "moved": 1,
        "gate_balance": gate_balance,
        "gate_owned": 1,
        "final_balance": gate_balance if cancel else [gate_balance[0], gate_balance[1] + amount],
        "outstanding": 0,
        "cleanup_attempts": 1,
    }


def run_native(server_path, root, bodies):
    from associated_operations_target import borrow, function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

    archive = make_archive(root, "migration_cleanup_probe", (HERE / "observer.c").read_text(), "-O2")
    authored = {}
    try:
        with server(server_path, root / "catalog") as client:
            builtin = publish(client.call, host_threads=True, movable_scope=True, key="migration-cleanup")
            workspace = client.call("create_package", {"name": "migrating_cleanup", "language_version": EDITION})
            record = "migrating_cleanup.Lease"
            operations = [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                {"op": "put_structure", "id": "lease", "name": record, "parents": [],
                 "fields": [{"name": "live", "type": "Bool"}], "copy_policy": "forbidden", "cleanup": "dispose"},
                {"op": "bind_structure", "name": record, "structure": local("lease"), "expected_structure": None},
                declaration("event_c", "fixture_event", archive), *binding("event_c", target=True),
                function("event", "(tag: I32) -> I32", bodies["event"]), *publish_as("event"),
                function("dispose", f"safe (self: {borrow(f'Structure<{record}>', 'exclusive')}) -> Unit", bodies["dispose"]),
                *publish_as("dispose", f"{record}.dispose"),
                function("worker", "async () -> I64", bodies["worker"]), *publish_as("worker"),
                function("run_case", "(cancel: Bool) -> Bool", bodies["run_case"]), *publish_as("run_case"),
                function("main", "() -> ExitStatus", bodies["main"]), *publish_as("main"),
            ]
            direct = [
                {**op, "canonical_body": bodies["worker"].replace("migrating_cleanup::event(",
                                                                  "migrating_cleanup::event_c(")}
                if op.get("id") == "worker" else op for op in operations
            ]
            refusal = client.call("apply_change_set",
                                  apply_request(workspace["workspace_id"], 0, "direct-c-async", direct),
                                  succeeds=False)
            require(refusal["code"] == "ValidationFailed" and
                    "requires a synchronous C import caller" in refusal["message"],
                    f"unexpected direct async import disposition: {refusal}")
            edited = client.call("apply_change_set",
                                 apply_request(workspace["workspace_id"], 0, "fixture", operations))
            for name in BODIES:
                identity = edited["identities"][name]
                uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{identity}"
                row = read_object(client, uri)["row"]
                expected = bodies[name]
                if name == "worker":
                    expected = expected.replace("record::migrating_cleanup::Lease",
                                                f"Record_{edited['identities']['lease']}")
                require("".join(row["canonical_body"].split()) == "".join(expected.split()),
                        f"stored body differs for {name}")
                authored[name] = {"implementation": identity,
                                  "template_sha256": sha256(bodies[name].encode()).hexdigest(),
                                  "stored_body_sha256": sha256(row["canonical_body"].encode()).hexdigest()}
            report = client.call("verify_workspace", scope(edited))["report"]["report"]
            primitives = {row["primitive"]: row["status"] for row in report.get("primitive_boundaries", [])}
            committed = client.call("commit_workspace", scope(edited))
            imported = client.call("import_package", {"path": committed["package_path"]})
            require(imported["snapshot_id"] == committed["snapshot_id"], "committed and imported snapshot differ")
            require(imported["snapshot_id"] == committed["snapshot_id"], "reimport identity differs")
            client.install_archives(archive)
            request = {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": True}
            artifact = Path(client.call("build_package", request)["artifact"])
            result = subprocess.run([artifact], capture_output=True, timeout=15, check=False)
            require(result.returncode == 0 and not result.stderr,
                    f"native fixture failed: {result.returncode}, {result.stdout!r}, {result.stderr!r}")
            observed = [json.loads(line) for line in result.stdout.splitlines()]
            for case in observed:
                case["trace"] = [EVENTS[code] for code in case["trace"]]
            require(observed == [expected_case(True), expected_case(False)],
                    f"unexpected effect or resource trace: {observed}")
            return {
                "body_identities": authored, "verification_status": report["status"], "primitive_boundaries": primitives,
                "direct_c_import_refusal": refusal,
                "publication": committed["snapshot_id"],
                "reimport_snapshot": imported["snapshot_id"], "reimport": imported["verification_status"],
                "build": request, "native_sha256": hash_file(artifact), "native_bytes": artifact.stat().st_size,
                "observer_archive_sha256": hash_file(archive), "observations": observed,
                "sampled_scratch_bytes": sum(path.stat().st_size for path in root.rglob("*") if path.is_file()),
            }
    finally:
        shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    require(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *SOURCES]),
            "current maintained source differs from the preregistered revision")
    build_inputs = ("draft/src/server", "draft/src/library",
                    "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    require(hash_file(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build_inputs]),
        "prepared server or its archived build inputs differ")
    sources = {name: hash_file(root / name) for name in SOURCES}
    tools = {name: hash_file(path) for name, path in {
        "server": args.server, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"]),
        "cc": Path(which("cc")), "ar": Path(which("ar")), "rustc": Path(which("rustc")),
        "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
    }.items()}
    specification = json.loads((HERE / "preregister.json").read_bytes())["expectations"]
    for label, cancel in (("cancel_between_writes", True), ("no_cancellation", False)):
        expected = expected_case(cancel)
        expected.pop("moved")
        expected["balance_at_gate"] = expected.pop("gate_balance")
        expected["owned_at_gate"] = expected.pop("gate_owned")
        require(expected == specification[label], "oracle disagrees with the preregistered expectations")
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"] for name in BODIES}
    sys.path.insert(0, str(root / TESTS))
    with TemporaryDirectory(prefix="llmlang-migration-cleanup-") as directory:
        work = Path(directory)
        scratch = work / "scratch"
        scratch.mkdir()
        with patch.dict(os.environ, {"TMPDIR": str(scratch)}):
            result = run_native(args.server, work, bodies)
    require(result["verification_status"] == "ASSUMPTIONS_RECORDED"
            and result["reimport"] == "unchecked", "unexpected evidence disposition")
    print(json.dumps({"baseline": BASELINE, "prepared_server_source": SERVER_SOURCE,
                      "python": platform.python_version(),
                      "host_arch": platform.machine(), "maintained_sources_sha256": sources,
                      "observer_source_sha256": hash_file(HERE / "observer.c"),
                      "tool_sha256": tools, **result}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
