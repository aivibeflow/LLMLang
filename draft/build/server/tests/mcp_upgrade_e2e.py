"""Upgrade a daemon-served MCP state directory across releases and verify
rollback, multi-client coordination, and interruption recovery.

The old release must be daemon-capable: the suite seeds the catalog through
the bundled daemon manager, the supervisor adopts that daemon, and every
later release is booted as a daemon by the upgrade dance itself. The suite
covers the daemon-era 11 to 12 route; earlier formats migrate offline with
--migrate-vN-copy before a state directory reaches the supervisor.
"""

import argparse
from contextlib import suppress
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SERVER = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER))

from mcp_client import (UpgradeInProgress, connect_http, connect_state_dir,
                        endpoint_alive, ensure_daemon, read_endpoint)
from mcp_supervisor import _connect_release, stop_daemon


def call(client, name, args, *, error=None, message=None):
    reply = client.call_tool(name, args)
    if error:
        assert reply["isError"], reply
        failure = json.loads(reply["content"][0]["text"])
        assert failure["code"] == error, failure
        if message is not None:
            assert message in failure["message"], failure
        return
    assert not reply["isError"], reply
    return reply["structuredContent"]


def finished(client, operation):
    timeout = time.monotonic() + 180
    while operation["status"] == "running":
        assert time.monotonic() < timeout, operation
        time.sleep(0.05)
        operation = call(client, "upgrade_server", {"operation_id": operation["operation_id"]})
    return operation


def snapshot_id(program):
    encoded = json.dumps(["llmlang-server-snapshot/v1", program],
                         ensure_ascii=False, separators=(",", ":")).encode()
    return sha256(encoded).hexdigest()


def migrate_copy(executable, state, old_format):
    result = subprocess.run(
        [executable, "--state-store", "json", "--state-dir", state, f"--migrate-v{old_format}-copy"],
        capture_output=True, text=True, timeout=180,
    )
    assert result.returncode == 0, (result.stdout, result.stderr)
    return json.loads(result.stdout)


def check_legacy_pin(executable, state_file, directory, hello, builtin, builtin_version):
    """Convert an actual v11 snapshot-ID pin on an offline catalog copy."""
    state = directory / "legacy-pin"
    state.mkdir(mode=0o700)
    copy = state / "state.json"
    catalog = json.loads(state_file.read_text())
    program = catalog["snapshots"].pop(hello)
    assert snapshot_id(program) == hello
    assert program["manifest"]["dependencies"]["builtin"] == builtin_version
    program["manifest"]["dependencies"]["builtin"] = builtin
    legacy_id = snapshot_id(program)
    catalog["snapshots"][legacy_id] = program
    copy.write_text(json.dumps(catalog))
    converted = migrate_copy(executable, state, 11)
    assert set(converted["snapshot_ids"]) == set(catalog["snapshots"])
    mapped = converted["snapshot_ids"][legacy_id]
    assert mapped != legacy_id
    current = json.loads(copy.read_text())["snapshots"]
    assert legacy_id not in current
    assert snapshot_id(current[mapped]) == mapped
    assert current[mapped]["manifest"]["dependencies"]["builtin"] == builtin_version


def exercise(old, new, fixtures, directory, old_format):
    old_release = f"v{old_format}"
    state = directory / "state"
    builtin_path = fixtures / "packages/builtin"
    builtin_version = json.loads((builtin_path / "package.json").read_text())["selection"]["version"]
    seeded_profile = json.loads((builtin_path / "manifest.json").read_text())["profile"]
    snapshots = {}
    with connect_state_dir(state, str(old)) as client:
        builtin = call(client, "import_package", {"path": str(builtin_path)})["snapshot_id"]
        snapshots["builtin"] = builtin
        hello_path = fixtures / "examples/0001-hello-world"
        pins = json.loads((hello_path / "manifest.json").read_text())["dependencies"]
        packages = fixtures / "packages"
        dependencies = [("syscalls", packages / "syscalls")]
        if "stdlib" in pins:
            stdlib = packages / "stdlib"
            versioned = stdlib / pins["stdlib"]
            if versioned.is_dir():
                stdlib = versioned
            stdlib_pins = json.loads((stdlib / "manifest.json").read_text())["dependencies"]
            if "darwin_io" in stdlib_pins:
                dependencies.append(("darwin_io", packages / "darwin_io"))
            dependencies.append(("stdlib", stdlib))
        for name, path in dependencies:
            if path.is_dir():
                snapshots[name] = call(client, "import_package", {"path": str(path)})["snapshot_id"]
        hello = call(client, "import_package", {"path": str(hello_path)})["snapshot_id"]
        seeded = call(client, "build_package", {"snapshot_id": hello, "target": "linux-x86_64"})
        hello_behavior = subprocess.run([seeded["artifact"]], capture_output=True, timeout=10)
        assert hello_behavior.returncode == 0 and hello_behavior.stdout == b"Hello, world!\n", hello_behavior

    # Simulate a managed package, including an extra artifact that must survive regeneration.
    managed = state / "packages/builtin" / builtin_version
    shutil.copytree(builtin_path, managed)
    artifact = managed / "extra-artifact"
    artifact.write_bytes(b"\x00retained artifact\xff")
    state_file = state / "state.json"
    snapshots["0001-hello-world"] = hello
    old_catalog = state_file.read_text()
    check_legacy_pin(new, state_file, directory, hello, builtin, builtin_version)

    # This release passes migration and the staging smoke check but fails at the live path.
    failing = directory / "failing-release"
    live_attempt = directory / "live-attempt"
    failing.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        "from pathlib import Path\n"
        f"if sys.argv[sys.argv.index('--state-dir') + 1] == {str(state)!r}:\n"
        f"    Path({str(live_attempt)!r}).touch()\n"
        "    sys.exit(1)\n"
        f"os.execv({str(new)!r}, [{str(new)!r}, *sys.argv[1:]])\n"
    )
    failing.chmod(0o700)
    releases = directory / "releases.json"
    releases.write_text(json.dumps({
        "initial_version": old_release,
        "releases": {
            old_release: {"binary": str(old), "state_format": old_format},
            "bad": {"binary": str(failing), "state_format": 12},
            "v12": {"binary": str(new), "state_format": 12},
            "v12-next": {"binary": str(new), "state_format": 12},
            "v12-next2": {"binary": str(new), "state_format": 12},
        },
    }))
    releases.chmod(0o644)
    command = [sys.executable, "-B", str(SERVER / "mcp_supervisor.py"),
               "--state-dir", str(state), "--releases", str(releases)]
    with _connect_release(command) as client:
        assert "upgrade_server" in {tool["name"] for tool in client.request("tools/list")["tools"]}
        call(client, "upgrade_server", {"version": "unknown", "idempotency_key": "unknown"},
             error="UnknownRelease")
        bad = call(client, "upgrade_server", {"version": "bad", "idempotency_key": "bad"})
        assert bad["status"] == "running"
        bad = finished(client, bad)
        assert bad["status"] == "failed" and bad["version"] == old_release, bad
        assert state_file.read_text() == old_catalog
        assert artifact.read_bytes() == b"\x00retained artifact\xff"
        assert json.loads((managed / "manifest.json").read_text())["profile"] == seeded_profile

        request = {"version": "v12", "idempotency_key": "v12"}
        operation = call(client, "upgrade_server", request)
        assert operation["status"] == "running"
        repeated = call(client, "upgrade_server", request)
        assert repeated["operation_id"] == operation["operation_id"]
        operation = finished(client, operation)
        assert operation["status"] == "succeeded" and operation["version"] == "v12", operation
        assert live_attempt.is_file(), bad
        bootstrap = "llmlang://doc/bootstrap.md"
        assert any(item["uri"] == bootstrap for item in client.request("resources/list")["resources"])
        assert client.request("resources/read", uri=bootstrap)["contents"][0]["mimeType"] == "text/markdown"
        mapped = operation["snapshot_ids"]
        assert set(mapped) == set(snapshots.values())
        # A daemon-era catalog is already current-shaped: the migration
        # normalizes references in place and keeps snapshot identities.
        assert mapped[hello] == hello
        # Without archived programs the only executable is hello world, which
        # the migration reports as its smoke snapshot.
        assert operation.get("smoke_snapshot_id") == mapped[hello], operation
        backup = Path(operation["backup_path"])
        assert (backup / "state.json").read_text() == old_catalog
        assert json.loads((managed / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v15"
        assert json.loads((managed / "package.json").read_text())["snapshot_id"] == mapped[builtin]
        registry = json.loads((managed / "manifest.json").read_text())["language_component_registry_digest"]
        assert re.fullmatch(r"[0-9a-f]{64}", registry)
        for function in json.loads((managed / "functions.json").read_text()):
            assert re.fullmatch(r"[0-9a-f]{64}", function["functionSignatureHash"])
        assert call(client, "import_package", {"path": str(managed)})["snapshot_id"] == mapped[builtin]
        assert (managed / "README.md").read_bytes() == (builtin_path / "README.md").read_bytes()
        assert artifact.read_bytes() == (backup / artifact.relative_to(state)).read_bytes()
        assert artifact.read_bytes() == b"\x00retained artifact\xff"
        current = json.loads(state_file.read_text())["snapshots"]
        assert current[mapped[hello]]["manifest"]["dependencies"]["builtin"] == builtin_version
        rebuilt = call(client, "build_package", {
            "snapshot_id": mapped[hello], "target": "linux-x86_64",
        })
        behavior = subprocess.run([rebuilt["artifact"]], capture_output=True, timeout=10)
        assert (behavior.returncode, behavior.stdout, behavior.stderr) == (
            hello_behavior.returncode, hello_behavior.stdout, hello_behavior.stderr,
        ), behavior
        workspace = call(client, "create_package", {
            "name": "unsaved", "language_version": "0.1.0.0.0",
        })
        call(client, "apply_change_set", {
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "edit", "operations": [
                {"op": "set_version", "version": "1", "expected_version": None},
            ],
        })
        saved_workspace = workspace["workspace_id"]
    with _connect_release(command) as client:
        assert client.server["serverInfo"]["version"] == "v12"
        assert "llmlang://doc/bootstrap.md" in client.server["instructions"]
        assert call(client, "upgrade_server", request) == operation
        assert call(client, "inspect_workspace", {"workspace_id": saved_workspace})["revision"] == 1

    # Two supervisors share one daemon on the same state directory. A direct
    # HTTP client bypasses every supervisor; its edited workspace must not
    # block a same-format dance (the catalog is copied verbatim), the
    # bystander supervisor must observe UpgradeInProgress while the driver's
    # dance runs, and both must reconnect to the replacement daemon.
    with _connect_release(command) as driver, _connect_release(command) as bystander:
        endpoint = read_endpoint(state)
        with connect_http(endpoint["url"], token=endpoint["token"]) as foreign:
            direct = call(foreign, "create_package", {"name": "direct", "language_version": "0.1.0.0.0"})
            call(foreign, "apply_change_set", {
                "workspace_id": direct["workspace_id"], "expected_revision": 0,
                "idempotency_key": "direct-edit", "operations": [
                    {"op": "set_version", "version": "2", "expected_version": None},
                ],
            })
        assert call(bystander, "inspect_workspace", {"workspace_id": direct["workspace_id"]})["revision"] == 1
        shared = {"version": "v12-next2", "idempotency_key": "multi-client"}
        started = call(driver, "upgrade_server", shared)
        assert started["status"] == "running"
        bystander_request = {"version": "v12-next2", "idempotency_key": "bystander"}
        saw_progress = False
        deadline = time.monotonic() + 180
        while True:
            reply = bystander.call_tool("upgrade_server", bystander_request)
            if not reply.get("isError"):
                break
            failure = json.loads(reply["content"][0]["text"])
            assert failure["code"] == "UpgradeInProgress", failure
            saw_progress = True
            assert time.monotonic() < deadline, "the driver's dance never finished"
            time.sleep(0.05)
        assert saw_progress, "the bystander never observed the running dance"
        assert reply["structuredContent"]["status"] == "succeeded"
        assert reply["structuredContent"]["version"] == "v12-next2"
        done = call(driver, "upgrade_server", {"operation_id": started["operation_id"]})
        assert done["status"] == "succeeded" and done["version"] == "v12-next2", done
        assert all(done["snapshot_ids"][identifier] == identifier
                   for identifier in mapped.values())
        # The bystander's session died with the old daemon; its next request
        # must re-initialize over HTTP and see the migrated catalog.
        assert call(bystander, "inspect_workspace", {"workspace_id": saved_workspace})["revision"] == 1
        assert call(bystander, "inspect_workspace", {"workspace_id": direct["workspace_id"]})["revision"] == 1

        # When the daemon dies outside an upgrade, a supervisor restarts it
        # on demand while holding the upgrade lock.
        endpoint = read_endpoint(state)
        os.kill(endpoint["pid"], signal.SIGKILL)
        healed = None
        deadline = time.monotonic() + 60
        while healed is None:
            reply = bystander.call_tool("inspect_workspace", {"workspace_id": direct["workspace_id"]})
            if not reply.get("isError"):
                healed = reply["structuredContent"]
                break
            failure = json.loads(reply["content"][0]["text"])
            assert failure["code"] in ("ServerUnavailable", "RequestOutcomeUnknown"), failure
            assert time.monotonic() < deadline, "the daemon was never restarted"
            time.sleep(0.1)
        assert healed["revision"] == 1

    # Recreate a crash after the old directory was moved and before the new one was activated.
    # A detached daemon survives supervisor exit, so stop it before the
    # state directory is moved.
    stop_daemon(state)
    management = directory / ".state.upgrade"
    journal = management / "journal.json"
    interrupted = "interrupted"
    record = json.loads(journal.read_text())
    record["pending"] = interrupted
    record["operations"][interrupted] = {
        "operation_id": interrupted, "requested_version": "v12-next", "version": "v12",
        "idempotency_key": interrupted, "status": "running",
    }
    journal.write_text(json.dumps(record))
    scratch = management / interrupted
    scratch.mkdir()
    state.rename(scratch / "previous")
    with _connect_release(command) as client:
        recovered = call(client, "upgrade_server", {"operation_id": interrupted})
        assert recovered["status"] == "failed" and recovered["error"]["code"] == "UpgradeInterrupted"
        rebuilt = call(client, "build_package", {
            "snapshot_id": mapped[hello], "target": "linux-x86_64",
        })
        assert Path(rebuilt["artifact"]).is_file()
        next_release = call(client, "upgrade_server", {"version": "v12-next", "idempotency_key": "next"})
        next_release = finished(client, next_release)
        assert next_release["status"] == "succeeded" and next_release["version"] == "v12-next"
        assert all(next_release["snapshot_ids"][identifier] == identifier
                   for identifier in mapped.values())
        assert call(client, "inspect_workspace", {"workspace_id": saved_workspace})["revision"] == 1
    stop_daemon(state)


def check_foreign_guard(old, new, fixtures, directory, old_format):
    """A foreign client's edited workspace must block a migration route.

    The workspace is created through a direct HTTP session that never
    touches the supervisor; the guard discovers it from the daemon's
    persisted catalog and refuses the format migration with UnsavedWork
    before anything stops.
    """
    state = directory / "foreign-state"
    builtin_path = fixtures / "packages/builtin"
    with connect_state_dir(state, str(old)) as client:
        call(client, "import_package", {"path": str(builtin_path)})
    releases = directory / "foreign-releases.json"
    releases.write_text(json.dumps({
        "initial_version": "origin",
        "releases": {
            "origin": {"binary": str(old), "state_format": old_format},
            "v12": {"binary": str(new), "state_format": 12},
        },
    }))
    releases.chmod(0o644)
    command = [sys.executable, "-B", str(SERVER / "mcp_supervisor.py"),
               "--state-dir", str(state), "--releases", str(releases)]
    with _connect_release(command) as client:
        with connect_state_dir(state, str(old)) as foreign:
            workspace = call(foreign, "create_package", {"name": "foreign", "language_version": "0.1.0.0.0"})
            call(foreign, "apply_change_set", {
                "workspace_id": workspace["workspace_id"], "expected_revision": 0,
                "idempotency_key": "foreign-edit", "operations": [
                    {"op": "set_version", "version": "1", "expected_version": None},
                ],
            })
        call(client, "upgrade_server", {"version": "v12", "idempotency_key": "blocked"},
             error="UnsavedWork")
        # The guard refused before anything stopped: the daemon still serves
        # the foreign workspace through the supervisor.
        assert call(client, "inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == 1
        call(client, "upgrade_server", {"version": "v12", "idempotency_key": "blocked"},
             error="UnsavedWork")
    stop_daemon(state)


def check_upgrade_lock_guard(new, directory):
    """A manager must refuse a state directory whose upgrade flock is held.

    The supervisor holds <state-dir>.upgrade/upgrade.lock across its dance;
    ensure_daemon arbitrates on that same file, so a manager arriving while
    a dance owns the lock receives UpgradeInProgress instead of starting or
    adopting a daemon against a state directory the dance is about to move.
    Releasing the lock restores normal service, and the daemon started then
    serves the JSON store the suite requires.
    """
    state = directory / "locked-state"
    state.mkdir(mode=0o700)
    control = state.with_name(f".{state.name}.upgrade")
    control.mkdir(mode=0o700)
    with open(control / "upgrade.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            ensure_daemon(state, str(new))
        except UpgradeInProgress as error:
            assert "upgrade" in str(error).lower(), error
        else:
            raise AssertionError("ensure_daemon ignored a held upgrade flock")
    # With the lock released the same directory serves a daemon normally.
    ensure_daemon(state, str(new))
    endpoint = read_endpoint(state)
    assert endpoint_alive(endpoint), endpoint
    assert endpoint["store"] == "json", endpoint
    stop_daemon(state)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("old_draft", type=Path)
    parser.add_argument("--old-format", type=int, choices=(11,), default=11,
                        help="state format of the seeding release (the daemon-era route is 11 to 12)")
    args = parser.parse_args()
    # Every daemon in this suite must use the JSON state store: the upgrade
    # journal and the migration tooling are defined on state.json catalogs.
    os.environ["LLMLANG_STATE_STORE"] = "json"
    old = args.old.resolve()
    new = args.new.resolve()
    fixtures = args.old_draft.resolve()
    with tempfile.TemporaryDirectory(prefix="llmlang-upgrade-e2e-") as directory:
        try:
            exercise(old, new, fixtures, Path(directory), args.old_format)
            check_foreign_guard(old, new, fixtures, Path(directory), args.old_format)
            check_upgrade_lock_guard(new, Path(directory))
        finally:
            # A failure mid-suite must not leak detached daemons.
            for state in (Path(directory) / "state", Path(directory) / "foreign-state",
                          Path(directory) / "locked-state"):
                with suppress(OSError):
                    stop_daemon(state)
    print("MCP upgrade, snapshot mapping, rollback, and interruption recovery passed")


if __name__ == "__main__":
    main()
