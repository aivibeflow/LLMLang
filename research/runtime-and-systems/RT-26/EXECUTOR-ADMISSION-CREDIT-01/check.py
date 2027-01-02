"""Exercise ordinary independent movable-child admission around a live cancelled read."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
HELPS = "draft/build/server/tests"
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BUILD = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
SYMBOL = "fixture_credit_event"


def digest(path):
    """Identify the exact artifact or local input bytes."""
    with Path(path).open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def checkout_scope(root):
    """Check server provenance and pin the actual supported submission declaration and gate."""
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PROTOCOL["prepared_source"], PROTOCOL["baseline"], "--", *BUILD],
        cwd=root)
    files = {}
    for path, expected in PROTOCOL["inputs"].items():
        data = subprocess.check_output(["git", "show", f"{PROTOCOL['baseline']}:{path}"], cwd=root)
        assert sha256(data).hexdigest() == expected, path
        if path.startswith("draft/build/server/"):
            assert (root / path).read_bytes() == data, path
        files[path] = data.decode()
    meta = files["draft/src/server/builtin.rs"]
    native = files["draft/src/server/native_local_tasks.rs"]
    named = re.search(r'(?m)^\s*"task_submit_movable_child_i64" => \(\n(?:.+\n){4}', meta)
    assert named and '&["scope", "task"]' in named[0] and '-> Option<MovableChildI64>' in named[0]
    admission = native[native.index("    fn submit_movable("):native.index("    pub struct MovableChildI64")]
    assert "if !state.admission_open || state.dispatch_aborted" in admission
    assert "state.admit();" in admission
    return {"builtin_parameters": ["scope", "task"],
            "builtin_line": meta.count("\n", 0, named.start()) + 1,
            "native_gate_line": native[:native.index("if !state.admission_open || state.dispatch_aborted",
                                                   native.index("    fn submit_movable("))].count("\n") + 1}


def prepare(client, work):
    """Publish the unchanged ordinary fixture after a single-byte-budget attachment probe."""
    from associated_operations_target import function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, read_object, scope

    archive = make_archive(work, "credit_probe", (HERE / "probe.c").read_text(), "-O2")
    builtin = publish(client.call, host_threads=True, movable_scope=True, key="executor-credit-boundary")
    workspace = client.call("create_package", {"name": "credit_boundary", "language_version": EDITION})
    bodies = json.loads((HERE / "bodies.json").read_bytes())
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        declaration("event_c", SYMBOL, archive), *binding("event_c", target=True),
    ]
    for name, body in bodies.items():
        operations.extend([function(name, body["signature"], body["canonicalBody"]), *publish_as(name)])
    ordinary = "task_submit_movable_child_i64(scope, credit_boundary::b())"
    extra = "task_submit_movable_child_i64(scope, credit_boundary::b(), 3i64)"
    assert bodies["main"]["canonicalBody"].count(ordinary) == 1
    attempted = [
        {**op, "canonical_body": op["canonical_body"].replace(ordinary, extra)} if op.get("id") == "main" else op
        for op in operations
    ]
    refusal = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "explicit-three-byte", attempted),
                          succeeds=False)
    assert refusal["code"] == "ValidationFailed" and "argument" in refusal["message"], refusal
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "ordinary-two-children", operations))
    verify = client.call("verify_workspace", scope(edited))
    report = verify["report"]["report"]
    assert verify["report"]["ok"] and report["status"] == "ASSUMPTIONS_RECORDED", verify
    commit = client.call("commit_workspace", scope(edited))
    snapshot = commit["snapshot_id"]
    identities = {}
    for name, body in bodies.items():
        identity = edited["identities"][name]
        row = read_object(client, f"llmlang://snapshot/{snapshot}/object/functions/{identity}")["row"]
        actual = row["canonical_body"]
        assert "".join(actual.split()) == "".join(body["canonicalBody"].split()), (name, row)
        identities[name] = {"implementation": identity, "stored_sha256": sha256(actual.encode()).hexdigest(),
                            "template_sha256": sha256(body["canonicalBody"].encode()).hexdigest()}
    return builtin, commit, archive, {"body_identities": identities, "verify_status": report["status"],
                                      "archive_sha256": digest(archive),
                                      "byte_argument_refusal": {key: refusal[key] for key in ("code", "message")}}


def native_run(client, snapshot):
    """Build one exact application and run all three ordinary gate modes sequentially."""
    target = {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": True}
    build = client.call("build_package", target)
    assert build["snapshot_id"] == snapshot and build["verification_status"] == "unchecked", build
    assert {record["symbol"] for record in build["native_imports"].values()} == {SYMBOL}
    artifact = Path(build["artifact"])
    try:
        rows = {}
        for name, mode in (("open-before-ack", 0), ("open-after-ack", 1), ("closed-after-ack", 2)):
            result = subprocess.run([artifact], env=os.environ | {"LLMLANG_CREDIT_CASE": str(mode)},
                                    capture_output=True, timeout=15)
            assert result.returncode == 0 and not result.stderr, (name, result)
            rows[name] = {"exit": result.returncode, "rows": [json.loads(line) for line in result.stdout.splitlines()]}
        return {"artifact_sha256": digest(artifact), "artifact_bytes": artifact.stat().st_size,
                "target": target, "cases": rows}
    finally:
        artifact.unlink()


def main():
    """Verify exact maintained-source applicability and reproduce the scoped live comparison."""
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("checkout", type=Path)
    args.add_argument("server", type=Path)
    cfg = args.parse_args()
    source, server_path = cfg.checkout.resolve(strict=True), cfg.server.resolve(strict=True)
    scope = checkout_scope(source)
    assert digest(server_path) == PROTOCOL["server_sha256"]
    sys.path.insert(0, str(source / HELPS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="rt26-credit-boundary-") as tmp:
        work = Path(tmp)
        scratch = work / "scratch"
        scratch.mkdir()
        with patch.dict(os.environ, {"TMPDIR": str(scratch)}):
            try:
                with server(server_path, work / "author") as client:
                    builtin, commit, archive, identity = prepare(client, work)
                with server(server_path, work / "consumer") as client:
                    for package in (builtin, commit):
                        imported = client.call("import_package", {"path": package["package_path"]})
                        assert imported["snapshot_id"] == package["snapshot_id"]
                    assert imported["verification_status"] == "unchecked", imported
                    client.install_archives(archive)
                    native = native_run(client, commit["snapshot_id"])
            finally:
                shutdown_suite_daemons()
    tools = {name: digest(path) for name, path in {
        "server": server_path, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"]),
        "cc": Path(which("cc")), "ar": Path(which("ar")), "rustc": Path(which("rustc")),
        "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
    }.items()}
    result = {"protocol_sha256": digest(HERE / "protocol.json"), "source_scope": scope, "identity": identity,
              "snapshot": commit["snapshot_id"], "reimport_status": imported["verification_status"],
              "native": native, "tools": tools,
              "fixture_sha256": {name: digest(HERE / name) for name in ("bodies.json", "probe.c")}}
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
