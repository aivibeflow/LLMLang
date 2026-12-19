"""Replay an exact research quota adapter on the maintained native executor."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "913e03e8319d1ef79e4f023215262eeb292a365b"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
SOURCES = (
    "draft/adr/056-resource-accounting-and-attribution.md",
    "draft/build/server/README.md",
    "draft/build/server/atomic_builtins.py",
    "draft/build/server/mcp_client.py",
    "draft/src/server/builtin.rs",
    "draft/src/server/native_local_tasks.rs",
    f"{TESTS}/mcp_e2e.py",
    f"{TESTS}/mcp_test_daemon.py",
    f"{TESTS}/associated_operations_target.py",
    f"{TESTS}/c_import_target.py",
)
SIGNATURES = {"event": "(operation: I32) -> I32", "worker": "async () -> I64", "main": "() -> ExitStatus"}


def hash_file(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def expected_trace(inputs):
    """Expand the fixed event sequence against independent credit conservation."""
    limit = inputs["limit_bytes"]
    reservation = inputs["reservation_bytes"]
    used = len(inputs["pipe_bytes"].encode("ascii"))
    require(limit - reservation < inputs["competing_bytes"] <= limit - used,
            "declared test does not distinguish early admission from post-settlement admission")
    # Expected event deltas in reserved bytes, committed bytes and actual reads.
    steps = [
        ("reserve_a", reservation, 0, 0),
        ("refuse_b", 0, 0, 0),
        ("acknowledge_cancel", 0, 0, 0),
        ("refuse_b_after_ack", 0, 0, 0),
        ("read_result", 0, 0, 1),
        ("refuse_wrong_result", 0, 0, 0),
        ("settle_a", -reservation, used, 0),
        ("refuse_duplicate", 0, 0, 0),
        ("reserve_b_after_settlement", inputs["competing_bytes"], 0, 0),
    ]
    reserved = committed = reads = 0
    rows = []
    for event, reserved_delta, committed_delta, read_delta in steps:
        reserved += reserved_delta
        committed += committed_delta
        reads += read_delta
        free = limit - reserved - committed
        require(min(reserved, committed, free) >= 0, "invalid independent accounting")
        rows.append([event, reserved, committed, free, reads])
    return rows


def run_native(server_path, root, bodies, expected):
    from associated_operations_target import function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons

    archive = make_archive(root, "shared_read_budget_probe", (HERE / "provider.c").read_text(), "-O2")
    authored = {}
    try:
        with server(server_path, root / "catalog") as client:
            builtin = publish(client.call, host_threads=True, movable_scope=True, key="shared-read-budget")
            workspace = client.call("create_package", {"name": "read_budget", "language_version": EDITION})
            operations = [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                declaration("event_c", "fixture_budget_event", archive), *binding("event_c", target=True),
                declaration("settle_c", "fixture_budget_settle", archive), *binding("settle_c", target=True),
            ]
            for name, signature in SIGNATURES.items():
                operations.extend([function(name, signature, bodies[name]), *publish_as(name)])
            with_limit = [
                {**op, "canonical_body": bodies["main"].replace("    });", "    }, 5i64);")}
                if op.get("id") == "main" else op for op in operations
            ]
            refusal = client.call("apply_change_set",
                                  apply_request(workspace["workspace_id"], 0, "quota-argument", with_limit),
                                  succeeds=False)
            require(refusal["code"] == "ValidationFailed" and "argument" in refusal["message"],
                    f"unexpected movable-scope budget attachment disposition: {refusal}")
            edited = client.call("apply_change_set",
                                 apply_request(workspace["workspace_id"], 0, "fixture", operations))
            for name, template in bodies.items():
                identity = edited["identities"][name]
                uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{identity}"
                row = read_object(client, uri)["row"]
                require("".join(row["canonical_body"].split()) == "".join(template.split()),
                        f"stored body differs for {name}")
                authored[name] = {
                    "implementation": identity,
                    "template_sha256": sha256(template.encode()).hexdigest(),
                    "stored_body_sha256": sha256(row["canonical_body"].encode()).hexdigest(),
                }
            report = client.call("verify_workspace", scope(edited))["report"]["report"]
            committed = client.call("commit_workspace", scope(edited))
            imported = client.call("import_package", {"path": committed["package_path"]})
            require(imported["snapshot_id"] == committed["snapshot_id"], "reimport identity differs")
            client.install_archives(archive)
            request = {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": True}
            artifact = Path(client.call("build_package", request)["artifact"])
            result = subprocess.run([artifact], capture_output=True, timeout=15, check=False)
            require(result.returncode == 0 and not result.stderr,
                    f"native fixture failed: {result.returncode}, {result.stdout!r}, {result.stderr!r}")
            observed = [json.loads(line) for line in result.stdout.splitlines()]
            require(observed == expected, f"unexpected resource trace: {observed}")
            return {
                "body_identities": authored,
                "verification_status": report["status"],
                "primitive_boundaries": {row["primitive"]: row["status"]
                                         for row in report.get("primitive_boundaries", [])},
                "budget_attachment_refusal": {name: refusal[name] for name in ("code", "message")},
                "publication": committed["snapshot_id"],
                "reimport_snapshot": imported["snapshot_id"],
                "reimport": imported["verification_status"],
                "build": request,
                "native_sha256": hash_file(artifact),
                "native_bytes": artifact.stat().st_size,
                "provider_archive_sha256": hash_file(archive),
                "observations": observed,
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
    require(sys.platform == "linux" and platform.machine() == "x86_64", "unsupported measurement host")
    tools = {name: hash_file(path) for name, path in {
        "server": args.server, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"]),
        "cc": Path(which("cc")), "ar": Path(which("ar")), "rustc": Path(which("rustc")),
        "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
    }.items()}
    specification = json.loads((HERE / "preregister.json").read_bytes())
    expected = expected_trace(specification["inputs"])
    require(expected == specification["expectations"], "oracle differs from preregistration")
    bodies = {name: json.loads((HERE / f"{name}.body.json").read_bytes())["canonicalBody"] for name in SIGNATURES}
    sys.path.insert(0, str(root / TESTS))
    with TemporaryDirectory(prefix="llmlang-shared-read-budget-") as directory:
        work = Path(directory)
        scratch = work / "scratch"
        scratch.mkdir()
        with patch.dict(os.environ, {"TMPDIR": str(scratch)}):
            result = run_native(args.server, work, bodies, expected)
    require(result["verification_status"] == "ASSUMPTIONS_RECORDED"
            and result["reimport"] == "unchecked", "unexpected evidence disposition")
    print(json.dumps({
        "baseline": BASELINE,
        "prepared_server_source": SERVER_SOURCE,
        "python": platform.python_version(),
        "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
        "host": platform.uname()._asdict(),
        "maintained_sources_sha256": {name: hash_file(root / name) for name in SOURCES},
        "provider_source_sha256": hash_file(HERE / "provider.c"),
        "tool_sha256": tools,
        **result,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
