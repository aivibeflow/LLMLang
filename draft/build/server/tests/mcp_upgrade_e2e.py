"""Upgrade a daemon-served MCP state directory across releases and verify
rollback, multi-client coordination, and interruption recovery.

The old release must be daemon-capable: the suite seeds the catalog through
the bundled daemon manager, the supervisor adopts that daemon, and every
later release is booted as a daemon by the upgrade dance itself.
"""

import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SERVER = Path(__file__).resolve().parents[1]
ERRNO_PROGRAMS = ("0004-syscall-echo", "0005-syscall-copy")
sys.path.insert(0, str(SERVER))

from mcp_client import connect_http, connect_state_dir, read_endpoint
from mcp_supervisor import _connect_release, stop_daemon
from run_timing import step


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
    return hashlib.sha256(encoded).hexdigest()


BALANCE_CASES = (
    ((), (2, b"", b"invalid input\n")),
    ((b"30", b"11", b"5"), (0, b"committed 25 16 1\n", b"")),
    ((b"5", b"0", b"5"), (0, b"committed 0 5 1\n", b"")),
    ((b"0", b"11", b"5"), (1, b"insufficient funds 0 11 0\n", b"")),
    ((b"30", b"18446744073709551615", b"5"), (1, b"balance overflow 30 18446744073709551615 0\n", b"")),
    ((b"18446744073709551615", b"0", b"1"), (0, b"committed 18446744073709551614 1 1\n", b"")),
    ((b"18446744073709551616", b"0", b"1"), (2, b"", b"invalid input\n")),
    ((b"184467440737095516150", b"0", b"1"), (2, b"", b"invalid input\n")),
    ((b"30", b"11", b"0"), (2, b"", b"invalid input\n")),
    ((b"30", b"\xff", b"1"), (2, b"", b"invalid input\n")),
)


def balance_outcomes(executable):
    outcomes = []
    for args, expected in BALANCE_CASES:
        result = subprocess.run([executable, *args], capture_output=True, timeout=10)
        actual = (result.returncode, result.stdout, result.stderr)
        assert actual == expected, (args, actual, expected)
        outcomes.append(actual)
    return outcomes


def check_archived_errno(client, snapshots, mapped, current):
    for name in ERRNO_PROGRAMS:
        snapshot = mapped[snapshots[name]]
        functions = current[snapshot]["tables"]["functions"].values()
        assert all("builtin::errno_message" not in row["canonical_body"] for row in functions)
        assert any("vector::reserve" in row["canonical_body"] for row in functions)
        result = call(client, "build_package", {"snapshot_id": snapshot, "target": "linux-x86_64"})
        assert result["artifact"]


def exercise(old, new, fixtures, directory, old_format, *, ui_era=False):
    old_release = f"v{old_format}"
    retired_write = {"error": "MissingImplementation", "message": "builtin__write_utf8 has been retired"}
    state = directory / "state"
    builtin_path = fixtures / ("packages/builtin" if old_format >= 9 else "builtin")
    builtin_version = json.loads((builtin_path / "package.json").read_text())["selection"]["version"]
    seeded_profile = json.loads((builtin_path / "manifest.json").read_text())["profile"]
    snapshots = {}
    tcp_name = "0008-syscall-tcp-echo"
    tcp_fixture = fixtures / "examples" / tcp_name
    archived_tcp = ui_era or (old_format == 8 and (tcp_fixture / "package.json").is_file())
    copy_name = "0005-syscall-copy"
    copy_fixture = fixtures / "examples" / copy_name
    archived_copy = (old_format == 8 or ui_era) and (copy_fixture / "package.json").is_file()
    balance_name = "0010-balance-transfer"
    balance = fixtures / "examples" / balance_name
    archived_balance = (old_format == 8 or ui_era) and (balance / "package.json").is_file()
    archived_errno = archived_tcp and all((fixtures / "examples" / name / "package.json").is_file()
                                          for name in ERRNO_PROGRAMS)
    with connect_state_dir(state, str(old)) as client:
        builtin = call(client, "import_package", {"path": str(builtin_path)})["snapshot_id"]
        snapshots["builtin"] = builtin
        # A daemon-era hello world depends on stdlib and syscalls; import the
        # dependency closure whenever the draft provides those packages.
        for name in ("syscalls", "stdlib"):
            path = fixtures / "packages" / name
            if path.is_dir():
                snapshots[name] = call(client, "import_package", {"path": str(path)})["snapshot_id"]
        if ui_era:
            for name in ("libm", "linux.syscalls", "stdlib"):
                path = fixtures / "packages" / name
                if path.is_dir():
                    snapshots[name] = call(client, "import_package", {"path": str(path)})["snapshot_id"]
            snapshots["0009-syscall-hello-world"] = call(client, "import_package", {
                "path": str(fixtures / "examples/0009-syscall-hello-world"),
            })["snapshot_id"]
            snapshots["0002-echo"] = call(client, "import_package", {
                "path": str(fixtures / "examples/0002-echo"),
            })["snapshot_id"]
            snapshots["0003-calculator"] = call(client, "import_package", {
                "path": str(fixtures / "examples/0003-calculator"),
            })["snapshot_id"]
        if (archived_tcp or archived_copy) and not ui_era:
            syscall_fixture = fixtures / "examples/linux.syscalls"
            snapshots["linux.syscalls"] = call(client, "import_package", {
                "path": str(syscall_fixture),
            })["snapshot_id"]
        if archived_tcp:
            snapshots[tcp_name] = call(client, "import_package", {"path": str(tcp_fixture)})["snapshot_id"]
        if archived_copy:
            snapshots[copy_name] = call(client, "import_package", {"path": str(copy_fixture)})["snapshot_id"]
        if archived_balance:
            snapshots[balance_name] = call(client, "import_package", {"path": str(balance)})["snapshot_id"]
            assert snapshots[balance_name] == json.loads((balance / "package.json").read_text())["snapshot_id"]
        if archived_errno:
            for name in ERRNO_PROGRAMS:
                if name in snapshots:
                    continue
                snapshots[name] = call(client, "import_package", {
                    "path": str(fixtures / "examples" / name),
                })["snapshot_id"]
        hello_path = fixtures / "examples/0001-hello-world"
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
    catalog = json.loads(state_file.read_text())
    if old_format < 11:
        # Era catalogs carry a legacy snapshot-id dependency pin that the
        # migration rewrites to the selected version. A daemon-era release
        # refuses to open such a state (it takes --migrate-v11-copy to
        # convert), so the daemon-era run seeds version pins and exercises
        # an identity-preserving normalization instead.
        program = catalog["snapshots"].pop(hello)
        assert snapshot_id(program) == hello
        program["manifest"]["dependencies"]["builtin"] = builtin
        hello = snapshot_id(program)
        catalog["snapshots"][hello] = program
    snapshots["0001-hello-world"] = hello
    old_catalog = json.dumps(catalog)
    if ui_era:
        assert old_catalog.count("UI64") > 0
        print(f"Seeded v9 catalog with {old_catalog.count('UI64')} UI64 occurrences", flush=True)
    state_file.write_text(old_catalog)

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
        if old_format < 11:
            # Era binaries resolve legacy snapshot-id pins, so the edited
            # hello world still builds before the migration. Daemon-era
            # binaries resolve version pins only; for them the migration is
            # what turns the legacy pin back into a version.
            before = call(client, "build_package", {"snapshot_id": hello, "target": "linux-x86_64"})
            old_behavior = subprocess.run([before["artifact"]], capture_output=True, timeout=10)
            assert old_behavior.returncode == 0 and old_behavior.stdout == b"Hello, world!\n", old_behavior
        if ui_era:
            calculator_cases = (
                (b"20 / 4\n1 / 0\n", 0, b"5\n", b""),
                (b" " * 4095 + b"20 / 4\n", 0, b"5\n", b""),
                (b" " * 4096 + b"20 / 4", 0, b"5\n", b""),
                (b"  20\t\t/ \r4 \t\n", 0, b"5\n", b""),
                (b" \t \r\n", 1, b"", b"invalid input\n"),
                (b"20 / 4 junk\n", 1, b"", b"invalid input\n"),
                (b"-9223372036854775808 + 0\n", 0, b"-9223372036854775808\n", b""),
                (b"9223372036854775807 + 0\n", 0, b"9223372036854775807\n", b""),
                (b"-9223372036854775809 + 0\n", 1, b"", b"invalid input\n"),
                (b"9223372036854775808 + 0\n", 1, b"", b"invalid input\n"),
                (b"9223372036854775810 + 0\n", 1, b"", b"invalid input\n"),
            )
            before = call(client, "build_package", {
                "snapshot_id": snapshots["0003-calculator"], "target": "linux-x86_64",
            })
            for data, status, expected, diagnostic in calculator_cases:
                result = subprocess.run(
                    [before["artifact"]], input=data, capture_output=True, timeout=10,
                )
                assert (result.returncode, result.stdout, result.stderr) == (status, expected, diagnostic), result
        echo_cases = ((), (b"",), (b"", b""), (b"\xff", b"", b"line\nbreak"),
                      (b"a" * 8192, b"", b"b" * 4097))
        if ui_era:
            before = call(client, "build_package", {
                "snapshot_id": snapshots["0002-echo"], "target": "linux-x86_64",
            })
            for args in echo_cases:
                result = subprocess.run([before["artifact"], *args], capture_output=True, timeout=10)
                assert (result.returncode, result.stdout, result.stderr) == (0, b" ".join(args) + b"\n", b""), result
        if archived_copy:
            built = call(client, "build_package", {
                "snapshot_id": snapshots[copy_name], "target": "linux-x86_64",
            })
            assert Path(built["artifact"]).is_file(), built
        if archived_tcp:
            tcp_before = call(client, "build_package", {
                "snapshot_id": snapshots[tcp_name], "target": "linux-x86_64",
            })
            tcp_before = subprocess.run([tcp_before["artifact"]], capture_output=True, timeout=10)
            assert (tcp_before.returncode, tcp_before.stdout, tcp_before.stderr) == (
                0, b"LLMLang TCP echo\x00\xff\n", b"",
            ), tcp_before

        if archived_balance:
            before = call(client, "build_package", {
                "snapshot_id": snapshots[balance_name], "target": "linux-x86_64",
            })
            balance_before = balance_outcomes(before["artifact"])

        request = {"version": "v12", "idempotency_key": "v12"}
        operation = call(client, "upgrade_server", request)
        assert operation["status"] == "running"
        repeated = call(client, "upgrade_server", request)
        assert repeated["operation_id"] == operation["operation_id"]
        operation = finished(client, operation)
        if ui_era:
            print(json.dumps(operation, sort_keys=True, indent=2), flush=True)
        assert operation["status"] == "succeeded" and operation["version"] == "v12", operation
        assert live_attempt.is_file(), bad
        bootstrap = "llmlang://doc/bootstrap.md"
        assert any(item["uri"] == bootstrap for item in client.request("resources/list")["resources"])
        assert client.request("resources/read", uri=bootstrap)["contents"][0]["mimeType"] == "text/markdown"
        mapped = operation["snapshot_ids"]
        assert set(mapped) == set(snapshots.values())
        if old_format < 11:
            # A legacy-pin rewrite changes every rewritten snapshot's identity.
            assert all(old_id != new_id for old_id, new_id in mapped.items())
            assert mapped[hello] != hello
        else:
            # A daemon-era catalog is already current-shaped: the migration
            # normalizes references in place and keeps snapshot identities.
            assert mapped[hello] == hello
        executables = {mapped[old_id] for name, old_id in snapshots.items() if name.startswith("000")}
        if ui_era:
            smoke_name = "0009-syscall-hello-world"
        else:
            smoke_name = min(
                (name for name in (copy_name, tcp_name) if name in snapshots),
                key=snapshots.__getitem__, default=None,
            )
        if archived_errno:
            smoke_name = ERRNO_PROGRAMS[0]
        # Without archived programs the only executable is hello world, which
        # the migration reports as its smoke snapshot.
        native_smoke = mapped[snapshots[smoke_name]] if smoke_name is not None else mapped[hello]
        assert operation.get("smoke_snapshot_id") == native_smoke, operation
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
        if old_format < 11:
            # Era migrations retire builtin__write_utf8, so the migrated
            # hello world can no longer build. Daemon-era catalogs keep a
            # buildable program; its behavior must survive the migration.
            call(client, "build_package", {
                "snapshot_id": mapped[hello], "target": "linux-x86_64",
            }, **retired_write)
        else:
            rebuilt = call(client, "build_package", {
                "snapshot_id": mapped[hello], "target": "linux-x86_64",
            })
            behavior = subprocess.run([rebuilt["artifact"]], capture_output=True, timeout=10)
            assert (behavior.returncode, behavior.stdout, behavior.stderr) == (
                hello_behavior.returncode, hello_behavior.stdout, hello_behavior.stderr,
            ), behavior
        if archived_copy:
            assert len(current) == len(catalog["snapshots"])
            replacement = current[mapped[snapshots[copy_name]]]
            original = catalog["snapshots"][snapshots[copy_name]]
            assert replacement["manifest"]["dependencies"] == original["manifest"]["dependencies"]
            prior, = original["tables"]["functions"].values()
            function, = replacement["tables"]["functions"].values()
            assert (function["arch"], function["os"]) == (prior.get("arch", ""), prior.get("os", ""))
            signature = replacement["tables"]["function_signatures"][function["function_signature_hash"]]
            assert signature["function_signature_content"] == "(args: LaunchArgs) -> ExitStatus"
            source = (SERVER.parents[1] / "src/server/upgrade/syscall_copy.llm").read_text()
            setup, transfer, _ = source.partition("    let result = 'transfer:")
            assert transfer and function["canonical_body"].startswith(setup + transfer)
            assert "builtin::cstring_from_bytes" not in function["canonical_body"]
            migrated_builtin = current[mapped[builtin]]
            assert all(row["name"] != "builtin.cstring_from_bytes"
                       for row in migrated_builtin["tables"]["interfaces"].values())
            assert all("builtin__cstring_from_bytes" not in row["canonical_body"]
                       for row in migrated_builtin["tables"]["functions"].values())
            for optimize in (False, True):
                built = call(client, "build_package", {
                    "snapshot_id": mapped[snapshots[copy_name]], "target": "linux-x86_64", "optimize": optimize,
                })
                assert Path(built["artifact"]).is_file(), built
        if archived_errno:
            old_formatter = "builtin__errno_message("
            old_builtins = current[mapped[builtin]]["tables"]["functions"].values()
            assert all(old_formatter not in row["canonical_body"] for row in old_builtins)
            check_archived_errno(client, snapshots, mapped, current)
        if archived_tcp:
            result = call(client, "build_package", {
                "snapshot_id": mapped[snapshots[tcp_name]], "target": "linux-x86_64",
            })
            behavior = subprocess.run([result["artifact"]], capture_output=True, timeout=10)
            assert (behavior.returncode, behavior.stdout, behavior.stderr) == (
                tcp_before.returncode, tcp_before.stdout, tcp_before.stderr,
            ), behavior
        if archived_balance:
            identifier = mapped[snapshots[balance_name]]
            body = next(row["canonical_body"] for row in current[identifier]["tables"]["functions"].values()
                        if "invalid input" in row["canonical_body"])
            assert not any(op in body for op in (
                "builtin::write", "builtin::checked_", "builtin::push", "builtin::to_string",
                ".checked_", ".to_string()", ".push(",
            )), body
            result = call(client, "build_package", {"snapshot_id": identifier, "target": "linux-x86_64"})
            assert balance_outcomes(result["artifact"]) == balance_before
        if ui_era:
            old_builtins = catalog["snapshots"][builtin]["tables"]["functions"]
            bitcasts = {implementation for implementation, row in old_builtins.items()
                        if re.fullmatch(r"\{\s+builtin__(?:from|to)_bits_\w+\(value\)\s+\}",
                                        row["canonical_body"])}
            assert len(bitcasts) == 10, bitcasts
            widening = {implementation for implementation, row in old_builtins.items()
                        if row["canonical_body"] in {
                            f"{{\n    builtin__to_f64_{suffix}(value)\n}}" for suffix in ("f16", "e4m3fn", "e5m2")
                        }}
            assert len(widening) == 3, widening
            sqrt = {implementation for implementation, row in old_builtins.items()
                    if row["canonical_body"] in {
                        f"{{\n    builtin__sqrt_{suffix}(value)\n}}" for suffix in ("f64", "f32", "f16", "e4m3fn", "e5m2")
                    }}
            assert len(sqrt) == 5, sqrt
            narrowing = {implementation for implementation, row in old_builtins.items()
                         if row["canonical_body"] in {
                             f"{{\n    builtin__from_f64_{suffix}(value)\n}}" for suffix in ("f16", "e4m3fn", "e5m2")
                         }}
            assert len(narrowing) == 3, narrowing
            length = {implementation for implementation, row in old_builtins.items()
                      if row["canonical_body"] == "{\n    builtin__len(value)\n}"}
            assert length == {"c13a912da278de99b8b893c74af3ea26049c9e556468f48f8766823e38eb6328"}, length
            float_wrappers = bitcasts | widening | sqrt | narrowing
            old_libm = catalog["snapshots"][snapshots["libm"]]["tables"]["functions"]
            f16_rounding = {implementation for implementation, row in old_libm.items()
                            if "builtin::from_f64_f16(" in row["canonical_body"]
                            and "builtin::is_finite_f64(" in row["canonical_body"]}
            assert len(f16_rounding) == 4, f16_rounding
            finite_f64 = {implementation for implementation, row in old_builtins.items()
                          if row["canonical_body"] == "{\n    builtin__is_finite_f64(value)\n}"}
            assert len(finite_f64) == 1, finite_f64
            for name, old_id in snapshots.items():
                migrated = current[mapped[old_id]]
                assert snapshot_id(migrated) == mapped[old_id]
                assert migrated["manifest"]["language_version"] == "1.5.6.0.0"
                old_tables = catalog["snapshots"][old_id]["tables"]
                for table in ("function_signatures", "functions", "contracts", "contract_rules",
                              "interfaces", "bindings", "verification_obligations"):
                    if name in {"0002-echo", "0003-calculator", "0008-syscall-tcp-echo", balance_name, *ERRNO_PROGRAMS} and table == "verification_obligations":
                        continue
                    delta = 0
                    if name == "builtin" and table in {"functions", "interfaces", "bindings"}:
                        delta = -22 - len(float_wrappers | length)
                    elif table == "verification_obligations":
                        delta -= sum(
                            row.get("callee_impl_hash") in float_wrappers | length
                            or (name == "libm" and row.get("caller_impl_hash") in f16_rounding
                                and row.get("callee_impl_hash") in finite_f64)
                            for row in old_tables[table].values()
                        )
                    actual = len(migrated["tables"][table])
                    expected = len(old_tables[table]) + delta
                    assert actual == expected, (name, table, actual, expected)
                if name == "builtin":
                    bodies = {row["canonical_body"] for row in migrated["tables"]["functions"].values()}
                    retired = ("builtin__position", "builtin__next", "builtin__iter(", "builtin__iter_mut(", "builtin__zip(", "builtin__split(", "builtin__filter(", "builtin__join(", "builtin__unsigned_abs",
                               "builtin__size_of", "builtin__sockaddr_in_loopback",
                               "builtin__checked_add", "builtin__checked_sub", "builtin__checked_mul",
                               "builtin__sqrt_f64", "builtin__sqrt_f32", "builtin__sqrt_f16", "builtin__sqrt_e4m3fn", "builtin__sqrt_e5m2",
                               "builtin__to_vec", "builtin__extend_from_slice", "builtin__push(", "builtin__cstring_from_bytes",
                               "builtin__to_owned", "builtin__push_str", "builtin__to_string", "builtin__errno_message(",
                               "builtin__from_f64_f16", "builtin__from_f64_e4m3fn", "builtin__from_f64_e5m2", "builtin__len(")
                    assert all(all(primitive not in body for primitive in retired) for body in bodies)
                    for suffix in ("f16", "e4m3fn", "e5m2"):
                        narrowing_source = SERVER.parents[1] / "src/server/upgrade" / f"{suffix}_from_f64.llm"
                        assert f"{{ let value: F64 = value as F64; {narrowing_source.read_text().strip()} }}" in bodies
                    for suffix in ("f16", "e4m3fn", "e5m2"):
                        widening_source = SERVER.parents[1] / "src/server/upgrade" / f"{suffix}_to_f64.llm"
                        assert f"{{ ({widening_source.read_text().strip()}) as F32 }}" in bodies
                        assert not any(f"builtin__to_f64_{suffix}" in body for body in bodies)
                    assert not any(re.search(r"builtin__(?:from|to)_bits_", body) for body in bodies)
                if name == "libm":
                    bodies = {row["canonical_body"] for row in migrated["tables"]["functions"].values()}
                    assert any("bitcast::<" in body for body in bodies)
                    assert not any(f"builtin::from_f64_{suffix}(" in body for body in bodies
                                   for suffix in ("f16", "e4m3fn", "e5m2"))
                    assert not any(f"builtin::sqrt_{suffix}(" in body for body in bodies
                                   for suffix in ("f64", "f32", "f16", "e4m3fn", "e5m2"))
                    assert not any(f"builtin::to_f64_{suffix}" in body for body in bodies
                                   for suffix in ("f16", "e4m3fn", "e5m2"))
                    assert not any(re.search(r"builtin\s*::\s*(?:from|to)_bits_", body) for body in bodies)
                assert not any(re.search(r"builtin\s*::\s*len\s*\(", row["canonical_body"])
                               for row in migrated["tables"]["functions"].values())
                for row in migrated["tables"]["function_signatures"].values():
                    assert not any(f"UI{width}" in row["function_signature_content"]
                                   for width in (8, 16, 32, 64))
                if name in {"0001-hello-world", tcp_name, balance_name, *ERRNO_PROGRAMS}:
                    continue
                build = {"snapshot_id": mapped[old_id], "target": "linux-x86_64"}
                if name == "builtin":
                    call(client, "build_package", build, **retired_write)
                    continue
                result = call(client, "build_package", build)
                assert Path(result["artifact"]).is_file()
                print(f"{name} built {mapped[old_id]}")
                if name == "libm":
                    source = directory / "migrated_libm_bits.rs"
                    lines = ["use llmlang_native as native;", "fn main() {"]
                    for suffix, kind, word in [
                        ("e4m3fn", "native::F8E4M3FN", 8), ("e5m2", "native::F8E5M2", 8),
                        ("f16", "native::F16", 16), ("f32", "f32", 32), ("f64", "f64", 64),
                    ]:
                        function = result["exports"][f"libm.abs_{suffix}"]
                        sign = 1 << (word - 1)
                        for magnitude in (0, 1, sign - 1):
                            lines.append(f"assert_eq!(native::{function}({kind}::from_bits("
                                         f"{magnitude | sign:#x})).to_bits(), {magnitude:#x});")
                    for suffix, kind, word in (("e4m3fn", "F8E4M3FN", "u8"),
                                               ("e5m2", "F8E5M2", "u8"), ("f16", "F16", "u16")):
                        lines.extend([f"for bits in 0{word}..={word}::MAX {{",
                                      f"let input = native::{kind}::from_bits(bits);",
                                      "let wide = input.to_f64();"])
                        for name in ("trunc", "floor", "ceil", "round_ties_even"):
                            function = result["exports"][f"libm.{name}_{suffix}"]
                            lines.append(f"let expected = if wide.is_finite() {{ native::{kind}::from_f64(wide.{name}()) }}"
                                         " else { input };")
                            lines.append(f"assert_eq!(native::{function}(input).to_bits(), expected.to_bits());")
                        lines.append("}")
                    source.write_text("\n".join([*lines, "}"]), encoding="utf-8")
                    binary = directory / "migrated-libm-bits"
                    with step("compiler", "rustc migrated libm bit harness"):
                        subprocess.run(["rustc", "--edition=2021", "--extern",
                                        f"llmlang_native={result['artifact']}", "-o", binary, source],
                                       check=True, timeout=30)
                    with step("process", "migrated libm bit harness"):
                        subprocess.run([binary], check=True, timeout=10)
                if name == "0002-echo":
                    for args in echo_cases:
                        behavior = subprocess.run([result["artifact"], *args], capture_output=True, timeout=10)
                        assert (behavior.returncode, behavior.stdout, behavior.stderr) == (
                            0, b" ".join(args) + b"\n", b"",
                        ), behavior
                elif name == "0003-calculator":
                    for data, status, expected, diagnostic in calculator_cases:
                        behavior = subprocess.run(
                            [result["artifact"]], input=data, capture_output=True, timeout=10,
                        )
                        assert (behavior.returncode, behavior.stdout, behavior.stderr) == (
                            status, expected, diagnostic,
                        ), behavior
                elif mapped[old_id] in executables:
                    behavior = subprocess.run([result["artifact"]], capture_output=True, timeout=10)
                    assert (behavior.returncode, behavior.stdout, behavior.stderr) == (0, b"Hello, world!\n", b"")
                    print(f"{name} exit={behavior.returncode} stdout={behavior.stdout!r} stderr={behavior.stderr!r}")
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
            assert failure["code"] == "ServerUnavailable", failure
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
        if old_format < 11:
            call(client, "build_package", {
                "snapshot_id": mapped[hello], "target": "linux-x86_64",
            }, **retired_write)
        else:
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
    builtin_path = fixtures / ("packages/builtin" if old_format >= 9 else "builtin")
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("old_draft", type=Path)
    parser.add_argument("--old-format", type=int, choices=(6, 7, 8, 9, 10, 11), default=11)
    parser.add_argument("--ui-era", action="store_true", help="seed the v9 catalog from the UI-spelling era")
    args = parser.parse_args()
    if args.ui_era and args.old_format != 9:
        parser.error("--ui-era requires --old-format 9")
    # Every daemon in this suite must use the JSON state store: the upgrade
    # journal and the migration tooling are defined on state.json catalogs.
    os.environ["LLMLANG_STATE_STORE"] = "json"
    old = args.old.resolve()
    new = args.new.resolve()
    fixtures = args.old_draft.resolve()
    with tempfile.TemporaryDirectory(prefix="llmlang-upgrade-e2e-") as directory:
        exercise(old, new, fixtures, Path(directory), args.old_format, ui_era=args.ui_era)
        check_foreign_guard(old, new, fixtures, Path(directory), args.old_format)
    print("MCP upgrade, snapshot mapping, rollback, and interruption recovery passed")


if __name__ == "__main__":
    main()
