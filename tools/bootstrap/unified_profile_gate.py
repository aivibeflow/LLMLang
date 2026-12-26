"""Qualify the unified-profile publication and Stage 0 emission path.

This is the separate unified-profile gate that runs beside the pinned
historical conformance suite (plan item 122). It exercises the toolchain the
line owns end to end without manual intervention and without touching the
pinned historical revisions:

1. The shipped-package publisher's unified branch authors, verifies and
   commits one ``syscalls.unified-probe`` candidate through the shared
   unified publication helper (``unified_publishing.py``): unified IMPORTS
   rows, no version label, package name, import pins and ``version_hash``.
2. A fresh server imports the committed publication with the same identity
   and no label.
3. Stage 0 emits Rust from the committed unified package twice; the two
   emissions are byte-identical, and the compiled emission runs an oracle
   over the admitted checked-scalar body.
4. Fail-closed controls: unified authoring refuses a total-form body, and
   Stage 0 refuses a unified library whose native-package IMPORTS slot is
   only reachable through an executable bundle.

The gate starts one daemon per private state directory through the bundled
client's daemon manager and stops them when it ends. Run it with the built
``llmlang-server`` and ``llmlang-stage0`` executables:

```sh
PYTHONPATH=tools python3 -B tools/bootstrap/unified_profile_gate.py \
  --checkout "$PWD" --output /absolute/path/to/new-output \
  --server draft/build/server/target/debug/llmlang-server-conformance \
  --production-server draft/build/server/target/debug/llmlang-server \
  --stage0 draft/build/server/target/debug/llmlang-stage0
```

A successful run writes ``unified-profile-gate.json`` with the scope, the
published identifiers, the emitted Rust hash, and the refusal diagnostics.
"""

import argparse
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_conformance import BootstrapError, require


SCOPE = "unified-profile-stage0-publication-gate"


def symbol_of(source):
    """Return the one emitted implementation symbol of the library unit."""
    symbols = re.findall(r"fn (llmlang_source_[0-9a-f]{64})\b", source)
    require(len(symbols) == 1, f"expected one emitted implementation symbol, found {len(symbols)}")
    return symbols[0]


def oracle(source):
    """Append the oracle main over the probe's checked scalar identity."""
    symbol = symbol_of(source)
    return source + (
        f"\nfn main() {{\n"
        f"    assert_eq!({symbol}(20), Ok(20));\n"
        f"    assert_eq!({symbol}(-3), Ok(-3));\n"
        f"}}\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True,
                        help="llmlang-server executable used for the gate daemons")
    parser.add_argument("--production-server", type=Path,
                        help="also check that the ordinary daemon refuses the candidate profile")
    parser.add_argument("--stage0", type=Path, required=True,
                        help="llmlang-stage0 executable used for the emission")
    parser.add_argument("--rustc",
                        default=os.environ.get("RUSTC", "rustc"),
                        help="rustc used to compile the emitted Rust "
                             "(default: RUSTC from the environment, then rustc on PATH)")
    args = parser.parse_args()
    checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(checkout), "gate output must be outside the checkout")
    require(not output.exists(), f"the output directory must be new: {output}")
    output.mkdir(parents=True)
    server = args.server.resolve(strict=True)
    stage0 = args.stage0.resolve(strict=True)

    # The publisher modules live with the bundled client.
    client_root = checkout / "draft/build/server"
    sys.path.insert(0, str(client_root))
    from mcp_client import connect_state_dir
    from mcp_supervisor import stop_daemon
    from syscalls_package import unified_probe

    @contextmanager
    def probe_daemon(state_dir, executable, *, timeout):
        # connect_state_dir intentionally leaves its daemon running. Stop each
        # private instance while its endpoint and process record still exist.
        try:
            with connect_state_dir(state_dir, executable, timeout=timeout) as client:
                yield client
        finally:
            stop_daemon(state_dir)

    receipt = {"scope": SCOPE, "commands": [], "controls": {}}

    def command(label, argv, *, stdin=None, expect_exit=0):
        completed = subprocess.run(argv, input=stdin, capture_output=True, timeout=300)
        require(completed.returncode == expect_exit,
                f"{label}: exit {completed.returncode}, expected {expect_exit}: "
                f"{completed.stderr.decode(errors='replace')[:400]}")
        receipt["commands"].append({"name": label, "argv": [str(item) for item in argv],
                                    "exit": completed.returncode})
        return completed

    with TemporaryDirectory() as scratch:
        state = Path(scratch) / "author-state"
        with probe_daemon(str(state), str(server), timeout=300) as client:
            committed = unified_probe(client)
        require(committed.get("version") is None,
                "the unified publication must not carry a version label")
        require(committed.get("package_name") == "syscalls.unified-probe"
                and re.fullmatch("[0-9a-f]{64}", committed["version_hash"])
                and isinstance(committed.get("imports"), dict) and "snapshot_id" not in committed,
                "the publication must report the package name, version and import pins")
        package = Path(committed["package_path"])
        require(package.is_dir(), f"the committed package directory is missing: {package}")
        require((package / "package.pb").is_file() and (package / "manifest.pb").is_file()
                and not (package / "package.json").exists() and not (package / "manifest.json").exists(),
                "unified publication metadata must use Protobuf")
        receipt["publication"] = {"name": committed["package_name"],
                                  "imports": committed["imports"],
                                  "version_hash": committed["version_hash"],
                                  "package_path": str(package)}

        if args.production_server:
            production = args.production_server.resolve(strict=True)
            with probe_daemon(str(Path(scratch) / "production-state"),
                                   str(production), timeout=300) as client:
                # Replay a real conformance publication through the ordinary daemon.
                for method, params in (
                    ("create_package", {"name": "early", "language_version": "2.5.8.1.1",
                                        "unified": True}),
                    ("import_package", {"path": str(package)}),
                ):
                    reply = client.call_tool(method, params)
                    result = json.loads(reply["content"][0]["text"])
                    require(reply.get("isError") and "UnsupportedProfile" in str(result)
                            and "AG-3" in str(result),
                            f"unexpected production response to {method}: {result}")
                    receipt["controls"][f"production_refuses_{method}"] = True

        # The same publication imports into a fresh server without a label.
        fresh_state = Path(scratch) / "import-state"
        with probe_daemon(str(fresh_state), str(server), timeout=300) as client:
            def call(name, arguments):
                reply = client.call_tool(name, arguments)
                result = json.loads(reply["content"][0]["text"])
                if reply.get("isError"):
                    raise BootstrapError(f"{name}: {result}")
                return result

            imported = call("import_package", {"path": str(package)})
            require("snapshot_id" not in imported and all(imported[key] == committed[key]
                    for key in ("package_name", "version_hash", "imports")),
                    "the imported publication must preserve its exact version and import pins")
            require(imported.get("version") is None,
                    "the imported unified publication must not carry a version label")

            # Control: unified authoring refuses a total-form body before
            # publication, so Stage 0 never sees one from this path.
            workspace = call("create_package", {
                "name": "syscalls.unified-probe-refusal",
                "language_version": "2.5.8.1.1", "unified": True,
            })
            try:
                call("apply_change_set", {
                    "workspace_id": workspace["workspace_id"],
                    "expected_revision": workspace["revision"],
                    "idempotency_key": "unified-gate-total-refusal",
                    "operations": [
                        {"op": "put_contract", "id": "plain", "rules": []},
                        {"op": "put_function", "id": "total", "signature": "(value: I32) -> I32",
                         "canonical_body": "{ total_scalar({ return value; }) }",
                         "provided_contract": {"local": "plain"}},
                    ],
                })
            except BootstrapError as error:
                require("total and overflow-option unified bodies are outside this increment" in str(error),
                        f"unexpected total-form refusal: {error}")
                receipt["controls"]["authoring_refuses_total_form"] = True
            else:
                raise BootstrapError("unified authoring accepted a total-form body")

        # Stage 0 emits the committed unified library twice, byte-identical.
        first = command("stage0-emit-first", [str(stage0), str(package)])
        second = command("stage0-emit-second", [str(stage0), str(package)])
        require(first.stdout == second.stdout and first.stdout and not first.stderr,
                "the two unified emissions differ or are empty")
        source = first.stdout.decode()
        receipt["emitted_rust_sha256"] = sha256(first.stdout).hexdigest()

        # Control: a unified library with a native-package slot is only
        # reachable through an executable bundle.
        state = Path(scratch) / "slot-state"
        with probe_daemon(str(state), str(server), timeout=300) as client:
            def call(name, arguments):
                reply = client.call_tool(name, arguments)
                result = json.loads(reply["content"][0]["text"])
                if reply.get("isError"):
                    raise BootstrapError(f"{name}: {result}")
                return result

            call("import_package", {"path": str(package)})
            probe_hash = committed["version_hash"]
            consumer = call("create_package", {
                "name": "syscalls.unified-probe-consumer",
                "language_version": "2.5.8.1.1", "unified": True,
            })
            applied = call("apply_change_set", {
                "workspace_id": consumer["workspace_id"],
                "expected_revision": consumer["revision"],
                "idempotency_key": "unified-gate-slot-consumer",
                "operations": [
                    {"op": "put_import", "library": "syscalls.unified-probe",
                     "type": "native_package", "version": probe_hash},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_function", "id": "local", "signature": "() -> I32",
                     "canonical_body": "{ return 1i32; }",
                     "provided_contract": {"local": "plain"}},
                    {"op": "put_interface", "id": "api", "signature": "() -> I32",
                     "name": "syscalls.unified-probe-consumer.local",
                     "public_contract": {"local": "plain"}},
                    {"op": "bind", "interface": {"local": "api"},
                     "implementation": {"local": "local"}, "expected_implementation": None},
                ],
            })
            committed_consumer = call("commit_workspace", {
                "workspace_id": consumer["workspace_id"],
                "expected_revision": applied["revision"],
            })
        slot_package = Path(committed_consumer["package_path"])
        refused = subprocess.run([str(stage0), str(slot_package)], capture_output=True, timeout=300)
        require(refused.returncode == 1 and not refused.stdout
                and b"requires a bundle for unified package dependencies" in refused.stderr,
                f"the slot library must refuse through the bundle diagnostic: "
                f"{refused.stderr.decode(errors='replace')[:400]}")
        receipt["controls"]["stage0_refuses_slot_library"] = True

        # The emitted Rust compiles and passes the oracle.
        work = Path(scratch) / "work"
        work.mkdir()
        unit = work / "unified_probe.rs"
        unit.write_text(oracle(source), encoding="utf-8")
        binary = work / "unified_probe"
        command("rustc", [args.rustc, "--edition=2021", "-C", "opt-level=0",
                          "-C", "overflow-checks=yes", str(unit), "-o", str(binary)])
        command("oracle", [str(binary)])

    receipt_path = output / "unified-profile-gate.json"
    receipt_path.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n",
                            encoding="utf-8")
    print(receipt_path)


if __name__ == "__main__":
    try:
        main()
    except (BootstrapError, KeyError, TypeError, ValueError, OSError) as error:
        raise SystemExit(f"{error}\n")
